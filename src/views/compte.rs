//! Inscription, connexion, profil.
use std::{
    net::IpAddr,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::{
    auth::{LoginGuard, Rang, permissions::user_groups},
    prelude::{
        runique_users::{Column as CompteColonne, Entity as Compte},
        *,
    },
};
use sea_orm::{QueryTrait, SqlErr};

use super::{joueur_connecte, niveau::erreur, vers};
use crate::{
    entities::joueur,
    forms::{ConnexionForm, InscriptionForm, ProfilForm, SuppressionForm},
    progression,
};

/// La durée du lien d'activation, et d'un compte qui ne l'a pas ouvert.
const JOUR: std::time::Duration = std::time::Duration::from_secs(86_400);
const HEURE: std::time::Duration = std::time::Duration::from_secs(3_600);
/// Deux ans sans connexion : le compte est abandonné.
const ABANDON: std::time::Duration = std::time::Duration::from_secs(2 * 365 * 86_400);

const COMPTE_CREE: &str =
    "Compte créé. Ouvrez le lien reçu par courriel dans les 24 heures pour l'activer.";
const IDENTIFIANT_PRIS: &str = "Cet identifiant est déjà pris.";
/// Au-delà, les demandes suivantes ne sont plus retenues.
const RETENUES_MAX: usize = 10_000;

/// Les identifiants demandés avec un courriel déjà inscrit. Un compte créé
/// prendrait l'identifiant pendant 24 heures : sans cette liste, le redemander
/// dirait si le courriel est connu.
static RETENUS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

fn retenir(identifiant: &str) {
    let mut retenus = RETENUS.lock().unwrap_or_else(PoisonError::into_inner);
    retenus.retain(|_, depuis| depuis.elapsed() < JOUR);
    if retenus.len() < RETENUES_MAX {
        retenus.insert(identifiant.to_string(), Instant::now());
    }
}

fn est_retenu(identifiant: &str) -> bool {
    RETENUS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(identifiant)
        .is_some_and(|depuis| depuis.elapsed() < JOUR)
}

/// Cinq échecs d'une adresse sur un compte : dix minutes sans connexion.
static GARDE: LazyLock<LoginGuard> =
    LazyLock::new(|| LoginGuard::new().max_attempts(5).lockout_secs(600));

/// Un compte vu d'une adresse : se tromper exprès ne bloque pas les autres.
/// En IPv6, un abonné a tout un /64. L'identifiant est coupé, car il reste en
/// mémoire.
fn cle_de_connexion(identifiant: &str, ip: IpAddr) -> String {
    let reseau = match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}", s[0], s[1], s[2], s[3])
        }
    };
    let compte: String = identifiant
        .trim()
        .to_lowercase()
        .chars()
        .take(100)
        .collect();
    format!("{reseau} {compte}")
}

/// Supprime les comptes jamais activés ou abandonnés, au démarrage puis toutes
/// les heures, et oublie les échecs de connexion périmés.
pub fn demarrer_nettoyage(db: DatabaseConnection) {
    GARDE.spawn_cleanup(std::time::Duration::from_secs(600));
    tokio::spawn(async move {
        let mut passage = tokio::time::interval(HEURE);
        loop {
            passage.tick().await;
            match supprimer_jamais_actives(&db).await {
                Ok(0) => {}
                Ok(nombre) => tracing::info!(nombre, "comptes jamais activés supprimés"),
                Err(e) => tracing::error!(erreur = %e, "comptes jamais activés non supprimés"),
            }
            match supprimer_abandonnes(&db).await {
                Ok(0) => {}
                Ok(nombre) => tracing::info!(nombre, "comptes abandonnés supprimés"),
                Err(e) => tracing::error!(erreur = %e, "comptes abandonnés non supprimés"),
            }
        }
    });
}

/// Un compte désactivé par l'équipe garde sa date d'activation : il reste.
async fn supprimer_jamais_actives(db: &DatabaseConnection) -> Result<u64, DbErr> {
    let limite = Utc::now().naive_utc() - JOUR;
    let supprimes = Compte::delete_many()
        .filter(CompteColonne::ActivatedAt.is_null())
        .filter(CompteColonne::CreatedAt.lt(limite))
        .filter(CompteColonne::IsSuperuser.eq(false))
        .filter(CompteColonne::IsDirigeant.eq(false))
        .filter(CompteColonne::IsAdmin.eq(false))
        .exec(db)
        .await?;
    Ok(supprimes.rows_affected)
}

/// Aucune connexion depuis deux ans. Restent les comptes de l'équipe : un rang,
/// ou un groupe, dont la connexion à l'administration n'est pas notée.
async fn supprimer_abandonnes(db: &DatabaseConnection) -> Result<u64, DbErr> {
    let limite = Utc::now().naive_utc() - ABANDON;
    let revenus = joueur::Entity::find()
        .select_only()
        .column(joueur::Column::CompteId)
        .filter(joueur::Column::DerniereConnexion.gte(limite))
        .into_query();
    let en_groupe = user_groups::Entity::find()
        .select_only()
        .column(user_groups::Column::UserId)
        .into_query();
    let supprimes = Compte::delete_many()
        .filter(CompteColonne::CreatedAt.lt(limite))
        .filter(CompteColonne::IsSuperuser.eq(false))
        .filter(CompteColonne::IsDirigeant.eq(false))
        .filter(CompteColonne::IsAdmin.eq(false))
        .filter(CompteColonne::Id.not_in_subquery(revenus))
        .filter(CompteColonne::Id.not_in_subquery(en_groupe))
        .exec(db)
        .await?;
    Ok(supprimes.rows_affected)
}

pub async fn inscription(mut request: Request) -> AppResult<Response> {
    if request.user.is_some() {
        return Ok(vers("/themes"));
    }
    let form: InscriptionForm = request.form("inscription");
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(valide) => valide.into_form(),
        Err(form) => {
            context_update!(request => { "title" => "Inscription", "inscription_form" => &form });
            return request.render("auth/inscription.html");
        }
    };

    // Sans mailer, personne ne recevrait le lien : le compte est actif de suite.
    let par_courriel = mailer_configured();
    if par_courriel {
        let db = request.engine.db.clone();
        let identifiant = form.cleaned::<String>("username").unwrap_or_default();
        let courriel = form.cleaned::<String>("email").unwrap_or_default();
        if est_retenu(&identifiant)
            || BuiltinUserEntity::find_by_username(&db, &identifiant)
                .await
                .is_some()
        {
            erreur(form.forms_mut(), "username", IDENTIFIANT_PRIS);
            context_update!(request => { "title" => "Inscription", "inscription_form" => &form });
            return request.render("auth/inscription.html");
        }
        // La page répond comme pour un compte créé. Seul le propriétaire du
        // courriel apprend qu'il est déjà inscrit.
        if let Some(compte) = BuiltinUserEntity::find_by_email(&db, &courriel).await {
            retenir(&identifiant);
            prevenir_deja_inscrit(&request, &compte).await?;
            success!(request.notices => COMPTE_CREE);
            return Ok(vers("/connexion"));
        }
    }
    let compte = match form.creer(&request.engine.db, !par_courriel).await {
        Ok(compte) => compte,
        // Pris entre la vérification et l'écriture : ne pas dire lequel des deux.
        Err(e)
            if par_courriel
                && matches!(e.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) =>
        {
            erreur(
                form.forms_mut(),
                "username",
                "Le compte n'a pas été créé. Réessayez.",
            );
            context_update!(request => { "title" => "Inscription", "inscription_form" => &form });
            return request.render("auth/inscription.html");
        }
        Err(e) => {
            form.forms_mut().database_error(&e);
            context_update!(request => { "title" => "Inscription", "inscription_form" => &form });
            return request.render("auth/inscription.html");
        }
    };
    if par_courriel {
        envoyer_activation(&request, &compte).await?;
        success!(request.notices => COMPTE_CREE);
        return Ok(vers("/connexion"));
    }
    ouvrir_session(&request, &compte).await
}

async fn envoyer_activation(request: &Request, compte: &runique_users::Model) -> AppResult<()> {
    let echec = |message: &str| {
        Box::new(AppError::new(ErrorContext::generic(
            StatusCode::INTERNAL_SERVER_ERROR,
            message,
        )))
    };
    let jeton = reset_token::generate(&request.engine.db, compte.id, JOUR)
        .await
        .map_err(|_| echec("jeton d'activation non créé"))?;
    let base = request
        .public_url()
        .ok_or_else(|| echec("adresse publique absente"))?;
    let envoi = Email::new()
        .to(compte.email.clone())
        .subject("Activez votre compte hack-runique")
        .html(format!(
            "<p>Bonjour,</p><p><a href=\"{base}/activer/{jeton}\">Activer mon compte</a></p>\
             <p>Ce lien est valable 24 heures. Sans activation, le compte est ensuite supprimé.</p>"
        ))
        .send()
        .await;
    if let Err(e) = envoi {
        tracing::error!(erreur = %e, "courriel d'activation non envoyé");
    }
    Ok(())
}

async fn prevenir_deja_inscrit(request: &Request, compte: &runique_users::Model) -> AppResult<()> {
    let base = request.public_url().ok_or_else(|| {
        Box::new(AppError::new(ErrorContext::generic(
            StatusCode::INTERNAL_SERVER_ERROR,
            "adresse publique absente",
        )))
    })?;
    let envoi = Email::new()
        .to(compte.email.clone())
        .subject("Vous avez déjà un compte hack-runique")
        .html(format!(
            "<p>Bonjour,</p><p>Une inscription vient d'être demandée avec votre adresse, qui a déjà un compte. Rien n'a changé.</p>\
             <p>Si c'était vous : <a href=\"{base}/connexion\">connectez-vous</a>, ou <a href=\"{base}/forgot-password\">changez votre mot de passe</a> si vous l'avez oublié. \
             Sinon, ignorez ce message.</p>"
        ))
        .send()
        .await;
    if let Err(e) = envoi {
        tracing::error!(erreur = %e, "courriel « déjà inscrit » non envoyé");
    }
    Ok(())
}

/// Connecte, puis montre au joueur le pseudo qui lui a été donné.
async fn ouvrir_session(request: &Request, compte: &runique_users::Model) -> AppResult<Response> {
    if login(&request.session, compte, None, false).await.is_err() {
        warning!(request.notices => "Compte prêt : connectez-vous.");
        return Ok(vers("/connexion"));
    }
    let joueur = progression::joueur_du_compte(&request.engine.db, compte.id).await?;
    progression::noter_connexion(&request.engine.db, joueur.id).await?;
    success!(request.notices => format!("Bienvenue, {}. Ce pseudo se change dans le profil.", joueur.pseudo));
    Ok(vers("/themes"))
}

pub async fn activer(Path(jeton): Path<String>, request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    if let Some(id) = reset_token::consume(&db, &jeton).await
        && let Some(compte) = BuiltinUserEntity::activate_account(&db, id).await?
    {
        return ouvrir_session(&request, &compte).await;
    }
    warning!(request.notices => "Ce lien d'activation est invalide, expiré ou déjà utilisé.");
    Ok(vers("/connexion"))
}

pub async fn connexion(
    Extension(ClientIp(ip)): Extension<ClientIp>,
    mut request: Request,
) -> AppResult<Response> {
    if request.user.is_some() {
        return Ok(vers("/themes"));
    }
    let form: ConnexionForm = request.form("connexion");
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(valide) => valide.into_form(),
        Err(form) => {
            context_update!(request => { "title" => "Connexion", "connexion_form" => &form });
            return request.render("auth/connexion.html");
        }
    };
    let identifiant = form.cleaned::<String>("username").unwrap_or_default();
    let passe = form.cleaned::<String>("password").unwrap_or_default();
    let cle = cle_de_connexion(&identifiant, ip);
    let message = if let Some(reste) = GARDE.remaining_lockout_secs(&cle) {
        format!(
            "Trop d'échecs. Réessayez dans {} min.",
            reste.div_ceil(60).max(1)
        )
    } else if let Some(compte) = authenticate_user(&request.engine.db, &identifiant, &passe).await {
        GARDE.record_success(&cle);
        return ouvrir_session(&request, &compte).await;
    } else {
        GARDE.record_failure(&cle);
        "Identifiant ou mot de passe incorrect.".to_string()
    };
    erreur(form.forms_mut(), "password", &message);
    context_update!(request => { "title" => "Connexion", "connexion_form" => &form });
    request.render("auth/connexion.html")
}

/// POST seulement, avec le jeton CSRF : un lien ne doit pas déconnecter.
pub async fn deconnexion(request: Request) -> AppResult<Response> {
    if !request.prisme.csrf_valid {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    logout(&request.session, None).await?;
    Ok(vers("/"))
}

pub async fn profil(mut request: Request) -> AppResult<Response> {
    let Some(joueur) = joueur_connecte(&request).await? else {
        return Ok(vers("/connexion"));
    };
    let mut profil_form: ProfilForm = request.form("profil");
    if !profil_form.is_submitted() {
        profil_form
            .add_value("pseudo", &joueur.pseudo)
            .add_value("au_classement", &joueur.au_classement.to_string())
            .add_value("chrono", &joueur.chrono.to_string());
    }
    let profil_form = match ValidationForm::try_form(profil_form, &request).await {
        Ok(valide) => {
            let mut form = valide.into_form();
            match enregistrer_profil(&request.engine.db, joueur, &form).await {
                Ok(()) => {
                    success!(request.notices => "Profil enregistré.");
                    return Ok(vers("/profil"));
                }
                Err(e) if matches!(e.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) => {
                    erreur(form.forms_mut(), "pseudo", "Ce pseudo est déjà pris.");
                }
                Err(e) => form.forms_mut().database_error(&e),
            }
            form
        }
        Err(form) => form,
    };
    let suppression: SuppressionForm = request.form("suppression");
    let suppression = match ValidationForm::try_form(suppression, &request).await {
        Ok(valide) => {
            let mut form = valide.into_form();
            match supprimer(&request, &form).await? {
                Ok(reponse) => return Ok(reponse),
                Err(message) => erreur(form.forms_mut(), "password", message),
            }
            form
        }
        Err(form) => form,
    };
    context_update!(request => {
        "title" => "Profil",
        "profil_form" => &profil_form,
        "suppression_form" => &suppression,
    });
    request.render("profil.html")
}

async fn enregistrer_profil(
    db: &ADb,
    joueur: joueur::Model,
    form: &ProfilForm,
) -> Result<(), DbErr> {
    let pseudo = form.cleaned::<String>("pseudo").unwrap_or_default();
    let mut ligne: joueur::ActiveModel = joueur.into();
    ligne.pseudo = Set(pseudo.trim().to_string());
    ligne.au_classement = Set(form.cleaned::<bool>("au_classement").unwrap_or(false));
    ligne.chrono = Set(form.cleaned::<bool>("chrono").unwrap_or(false));
    ligne.update(db).await?;
    Ok(())
}

/// Supprime le compte, et avec lui son joueur, ses parties et ses tentatives
/// (`ON DELETE CASCADE`). Ses signalements restent, sans joueur.
/// `Err(message)` : refusé, rien n'est supprimé.
async fn supprimer(
    request: &Request,
    form: &SuppressionForm,
) -> AppResult<Result<Response, &'static str>> {
    let Some(connecte) = request.user.as_ref() else {
        return Ok(Ok(vers("/connexion")));
    };
    let db = &request.engine.db;
    let passe = form.cleaned::<String>("password").unwrap_or_default();
    let compte = authenticate_user(db, &connecte.username, &passe)
        .await
        .filter(|compte| compte.id == connecte.id);
    let Some(compte) = compte else {
        return Ok(Err("Mot de passe incorrect."));
    };
    if !matches!(Rang::from(&compte), Rang::Lambda) {
        return Ok(Err("Un compte de l'équipe ne se supprime pas d'ici."));
    }
    // Le rang est revérifié dans l'écriture : une promotion entre-temps ne
    // supprime rien.
    let supprime = Compte::delete_many()
        .filter(CompteColonne::Id.eq(compte.id))
        .filter(CompteColonne::IsSuperuser.eq(false))
        .filter(CompteColonne::IsDirigeant.eq(false))
        .filter(CompteColonne::IsAdmin.eq(false))
        .exec(db)
        .await?;
    if supprime.rows_affected != 1 {
        return Ok(Err("Le compte n'a pas pu être supprimé."));
    }
    if let Err(e) = request.engine.close_user_sessions(compte.id).await {
        tracing::warn!(erreur = %e, "sessions du compte supprimé non fermées");
    }
    logout(&request.session, None).await?;
    success!(request.notices => "Compte supprimé.");
    Ok(Ok(vers("/")))
}

#[cfg(test)]
mod tests {
    use super::{cle_de_connexion, est_retenu, retenir};

    fn cle(identifiant: &str, ip: &str) -> String {
        cle_de_connexion(identifiant, ip.parse().unwrap())
    }

    #[test]
    fn un_compte_vu_d_une_adresse_a_une_seule_cle() {
        assert_eq!(
            cle(" Lea ", "203.0.113.9"),
            cle("lea", "::ffff:203.0.113.9")
        );
        assert_eq!(
            cle("lea", "2001:db8:1:2::1"),
            cle("lea", "2001:db8:1:2:9::7")
        );
        assert_ne!(cle("lea", "203.0.113.9"), cle("lea", "203.0.113.8"));
        assert_ne!(cle("lea", "203.0.113.9"), cle("max", "203.0.113.9"));
        assert_ne!(cle("lea", "2001:db8:1:2::1"), cle("lea", "2001:db8:1:3::1"));
    }

    #[test]
    fn un_identifiant_retenu_est_dit_pris() {
        assert!(!est_retenu("retenu-par-le-test"));
        retenir("retenu-par-le-test");
        assert!(est_retenu("retenu-par-le-test"));
    }

    #[test]
    fn un_identifiant_geant_est_coupe() {
        assert!(cle(&"a".repeat(1_000_000), "203.0.113.9").len() < 150);
    }
}
