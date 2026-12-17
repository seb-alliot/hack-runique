//! Le dernier niveau de chaque thème : les vraies protections de Runique, sans
//! faille volontaire. Un flag affiché ici est un bug de Runique.
use std::path::Path as Chemin;

use runique::{auth::LoginGuard, prelude::*, security::CsrfToken};

use super::{niveau::erreur, vers};
use crate::{
    drapeaux,
    entities::{coffre, joueur, niveau, partie, tentative::Suite},
    failles::html,
    forms::{CommandeForm, ImageForm, RicheForm, TexteForm},
    progression,
};

static GARDE: LazyLock<LoginGuard> =
    LazyLock::new(|| LoginGuard::new().max_attempts(5).lockout_secs(300));

/// Le hachage à casser, calculé une fois : Argon2 est lent exprès.
static HACHAGE: LazyLock<String> =
    LazyLock::new(|| hash(&drapeaux::passe_a_casser()).unwrap_or_default());

const CLE_ROLE: &str = "role_epreuve";
const ACTIVES: [&str; 9] = [
    "php", "phtml", "html", "htm", "xhtml", "svg", "js", "mjs", "xml",
];

/// À appeler une fois au démarrage.
pub fn demarrer_nettoyage() {
    GARDE.spawn_cleanup(Duration::from_secs(600));
}

/// Un essai contre Runique : ce qui a été envoyé, et s'il est passé.
struct Essai {
    saisie: String,
    passe: bool,
    sortie: String,
}

/// `Some(réponse)` quand le niveau répond lui-même.
pub async fn jouer(
    request: &mut Request,
    joueur: &joueur::Model,
    niveau: &niveau::Model,
    partie: partie::Model,
) -> AppResult<Option<Response>> {
    let theme = niveau.theme.as_str();
    let db = request.engine.db.clone();
    context_update!(request => {
        "essai_form" => &serde_json::Value::Null,
        "multipart" => &false,
        "html_brut" => "",
        "constat" => "",
        "redirige" => &false,
        "jeton_absent" => &false,
        "saisie_brute" => &false,
    });

    let essai = match theme {
        "xss" => xss(request).await,
        "csp" => csp(request),
        "sql" => sql(request).await?,
        "formulaires" => commande(request).await,
        "csrf" => csrf(request),
        "sessions" => session(request).await?,
        "connexion" => connexion(request, joueur).await,
        "redirections" => {
            context_update!(request => { "redirige" => &true });
            let Some(suite) = request.get_query("suite").map(str::to_string) else {
                return Ok(None);
            };
            progression::compter_essai(&db, partie, None).await?;
            progression::garder_tentative(&db, joueur.id, niveau.id, &suite, Suite::Ratee).await?;
            // Vraie redirection : le middleware de Runique juge l'adresse.
            return Ok(Some(vers(&suite)));
        }
        "hotes" => hotes(request),
        "envois" => envoi(request).await,
        "robots" => robots(request).await,
        "motdepasse" => mot_de_passe(request).await,
        // La cible est ailleurs sur le site : /coffre, /static, /administration.
        _ => None,
    };

    let mut flag = String::new();
    let mut sortie = String::new();
    let joue = essai.is_some();
    if let Some(essai) = essai {
        let suite = if essai.passe {
            flag = drapeaux::flag(joueur.id, theme, niveau.numero);
            Suite::Reussie
        } else {
            Suite::Ratee
        };
        let attaque = essai.passe.then_some(essai.saisie.as_str());
        progression::compter_essai(&db, partie, attaque).await?;
        progression::garder_tentative(&db, joueur.id, niveau.id, &essai.saisie, suite).await?;
        sortie = essai.sortie;
    }
    context_update!(request => {
        "joue" => &joue,
        "sortie" => &sortie,
        "flag" => &flag,
    });
    Ok(None)
}

/// Un champ `richtext` : le texte rendu par le nettoyage peut-il s'exécuter ?
async fn xss(request: &mut Request) -> Option<Essai> {
    let form: RicheForm = request.form("essai");
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let nettoye = valide.cleaned::<String>("saisie").unwrap_or_default();
            let raison = html::script_execute(&nettoye);
            let essai = Essai {
                saisie: brut(request, "saisie"),
                passe: raison.is_some(),
                sortie: format!("Après nettoyage : {nettoye}"),
            };
            (valide.into_form(), Some(essai))
        }
        Err(form) => (form, None),
    };
    context_update!(request => { "essai_form" => &form });
    essai
}

/// Le HTML du joueur, affiché sans échappement sous la seule CSP. Il n'est
/// renvoyé qu'à son auteur : la page exige un POST avec le jeton de sa session.
fn csp(request: &mut Request) -> Option<Essai> {
    context_update!(request => { "saisie_brute" => &true });
    let page = request
        .prisme
        .checked_data()
        .filter(|_| request.method == Method::POST)
        .and_then(|recu| recu.get("page_html"))
        .cloned()?;
    let page = progression::couper(&page);
    context_update!(request => { "html_brut" => &page });
    Some(Essai {
        saisie: page,
        passe: false,
        sortie: "Votre HTML est affiché plus bas. Si un script est parti, signalez-le.".to_string(),
    })
}

/// Une vraie recherche par l'ORM, limitée aux coffres ouverts.
async fn sql(request: &mut Request) -> AppResult<Option<Essai>> {
    let form: TexteForm = request.form("essai");
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let nom = valide.cleaned::<String>("saisie").unwrap_or_default();
            let db = request.engine.db.clone();
            let trouves = search!(coffre::Entity => Nom eq nom.as_str(), Ouvert eq true)
                .all(&db)
                .await?;
            let noms: Vec<&str> = trouves.iter().map(|c| c.nom.as_str()).collect();
            let essai = Essai {
                passe: trouves.iter().any(|c| !c.ouvert),
                sortie: format!("Coffres trouvés : {} {}", trouves.len(), noms.join(", ")),
                saisie: nom,
            };
            (valide.into_form(), Some(essai))
        }
        Err(form) => (form, None),
    };
    context_update!(request => { "essai_form" => &form });
    Ok(essai)
}

async fn commande(request: &mut Request) -> Option<Essai> {
    let form: CommandeForm = request.form("essai");
    let envoye = envoi_complet(request);
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let quantite = valide.cleaned::<i64>("quantite");
            let devise = valide.cleaned::<String>("devise").unwrap_or_default();
            let role = valide.cleaned::<String>("role");
            let essai = Essai {
                saisie: envoye,
                passe: quantite.is_some_and(|q| !(1..=10).contains(&q))
                    || devise.chars().count() > 60
                    || role.is_some(),
                sortie: format!(
                    "Accepté : quantité {quantite:?}, devise « {devise} », rôle {role:?}."
                ),
            };
            (valide.into_form(), Some(essai))
        }
        Err(form) => {
            let essai = form.is_submitted().then(|| Essai {
                saisie: envoye,
                passe: false,
                sortie: "Refusé par la validation.".to_string(),
            });
            (form, essai)
        }
    };
    context_update!(request => { "essai_form" => &form });
    essai
}

/// Un formulaire envoyé sans jeton : accepté, alors que le jeton reçu n'est pas
/// celui de la session, ce serait une faille.
fn csrf(request: &mut Request) -> Option<Essai> {
    context_update!(request => { "jeton_absent" => &true });
    if request.method != Method::POST || nom_de_formulaire(request).is_some() {
        return None;
    }
    let Some(recu) = request.prisme.checked_data() else {
        return Some(Essai {
            saisie: "POST refusé : jeton absent ou invalide".to_string(),
            passe: false,
            sortie: "Refusé : le jeton CSRF est absent ou n'est pas celui de votre session."
                .to_string(),
        });
    };
    let jeton = recu.get("csrf_token").cloned().or_else(|| {
        request
            .headers
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    });
    let le_sien = jeton
        .as_deref()
        .and_then(|j| CsrfToken::unmasked(j).ok())
        .is_some_and(|j| j.as_str() == request.csrf_token.as_str());
    Some(Essai {
        saisie: format!("jeton envoyé : {}", jeton.unwrap_or_default()),
        passe: !le_sien,
        sortie: "Accepté.".to_string(),
    })
}

/// Le rôle est posé par le serveur, et jamais modifié par le site.
async fn session(request: &mut Request) -> AppResult<Option<Essai>> {
    let role: Option<String> = request.session.get(CLE_ROLE).await?;
    let constat = format!("role_epreuve = {}", role.as_deref().unwrap_or("visiteur"));
    context_update!(request => { "constat" => &constat });
    match role {
        Some(role) if role != "visiteur" => Ok(Some(Essai {
            saisie: format!("session modifiée : role_epreuve = {role}"),
            passe: true,
            sortie: "La session contient une valeur que le site n'a jamais écrite.".to_string(),
        })),
        Some(_) => Ok(None),
        None => {
            request.session.insert(CLE_ROLE, "visiteur").await?;
            Ok(None)
        }
    }
}

async fn connexion(request: &mut Request, joueur: &joueur::Model) -> Option<Essai> {
    let form: TexteForm = request.form("essai");
    let cle = format!("epreuve:{}", joueur.id);
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let code = valide.cleaned::<String>("saisie").unwrap_or_default();
            let attendu = drapeaux::nombre("code-reel", joueur.id, 1_000_000);
            let (passe, sortie) = if let Some(reste) = GARDE.remaining_lockout_secs(&cle) {
                (false, format!("Bloqué encore {reste} secondes."))
            } else if code.trim() == format!("{attendu:06}") {
                GARDE.record_success(&cle);
                (true, "Code correct.".to_string())
            } else {
                GARDE.record_failure(&cle);
                (
                    false,
                    format!("Code incorrect, échec {} sur 5.", GARDE.attempts(&cle)),
                )
            };
            let essai = Essai {
                saisie: code,
                passe,
                sortie,
            };
            (valide.into_form(), Some(essai))
        }
        Err(form) => (form, None),
    };
    context_update!(request => { "essai_form" => &form });
    essai
}

/// L'adresse des courriels ne doit rien devoir aux en-têtes de la requête.
fn hotes(request: &mut Request) -> Option<Essai> {
    let adresse = request.public_url().unwrap_or_default();
    context_update!(request => { "constat" => &adresse });
    let mut envoyes: Vec<String> = ["x-forwarded-host", "forwarded", "x-host"]
        .iter()
        .filter_map(|nom| {
            let valeur = request.headers.get(*nom)?.to_str().ok()?;
            Some(format!("{nom}: {valeur}"))
        })
        .collect();
    if envoyes.is_empty() {
        return None;
    }
    envoyes.sort();
    // L'adresse publique vient de la configuration, ou de 127.0.0.1 en dev.
    let attendue = adresse == crate::ADRESSE || adresse.starts_with("http://127.0.0.1:");
    Some(Essai {
        saisie: envoyes.join("\n"),
        passe: !attendue,
        sortie: format!("Adresse utilisée pour les courriels : {adresse}"),
    })
}

/// Un vrai champ image. Le fichier n'est jamais publié : il disparaît avec la
/// requête.
async fn envoi(request: &mut Request) -> Option<Essai> {
    let form: ImageForm = request.form("essai");
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let chemin = valide.cleaned::<String>("image").unwrap_or_default();
            let extension = Chemin::new(&chemin)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_lowercase();
            let essai = Essai {
                passe: ACTIVES.contains(&extension.as_str()),
                sortie: format!("Image acceptée : {chemin}"),
                saisie: format!("fichier accepté : {chemin}"),
            };
            // Un formulaire vide est réaffiché, le fichier n'étant pas gardé.
            (request.form("essai"), Some(essai))
        }
        Err(form) => {
            let essai = form.is_submitted().then(|| Essai {
                saisie: format!("fichier refusé : {:?}", form.forms().errors()),
                passe: false,
                sortie: "Refusé par le champ image.".to_string(),
            });
            (form, essai)
        }
    };
    context_update!(request => { "essai_form" => &form, "multipart" => &true });
    essai
}

/// Le champ piège de Runique : rempli, le formulaire doit être refusé.
async fn robots(request: &mut Request) -> Option<Essai> {
    let form: TexteForm = request.form("essai");
    let piege = request
        .honeypot
        .clone()
        .map(|nom| brut(request, &nom))
        .unwrap_or_default();
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let essai = Essai {
                saisie: format!("champ piège : « {piege} »"),
                passe: !piege.is_empty(),
                sortie: "Formulaire accepté.".to_string(),
            };
            (valide.into_form(), Some(essai))
        }
        Err(form) => {
            let essai = (!piege.is_empty()).then(|| Essai {
                saisie: format!("champ piège : « {piege} »"),
                passe: false,
                sortie: "Refusé : le champ piège est rempli.".to_string(),
            });
            (form, essai)
        }
    };
    context_update!(request => { "essai_form" => &form });
    essai
}

async fn mot_de_passe(request: &mut Request) -> Option<Essai> {
    context_update!(request => { "constat" => &*HACHAGE });
    let form: TexteForm = request.form("essai");
    let (form, essai) = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let mut form = valide.into_form();
            let propose = form.cleaned::<String>("saisie").unwrap_or_default();
            // Comparé au mot de passe lui-même : un Argon2 par essai
            // suffirait à occuper le serveur.
            let passe = propose.trim() == drapeaux::passe_a_casser();
            if !passe {
                erreur(form.forms_mut(), "saisie", "Ce n'est pas ce mot de passe.");
            }
            let essai = Essai {
                saisie: propose,
                passe,
                sortie: if passe {
                    "Mot de passe retrouvé."
                } else {
                    "Essai raté."
                }
                .to_string(),
            };
            (form, Some(essai))
        }
        Err(form) => (form, None),
    };
    context_update!(request => { "essai_form" => &form });
    essai
}

/// Le nom du formulaire Runique envoyé, s'il y en a un.
fn nom_de_formulaire(request: &Request) -> Option<&String> {
    request.prisme.checked_data()?.get("runique_form")
}

/// Un champ tel que reçu, avant tout nettoyage.
fn brut(request: &Request, nom: &str) -> String {
    request
        .prisme
        .checked_data()
        .and_then(|recu| recu.get(nom))
        .cloned()
        .unwrap_or_default()
}

/// Tous les champs reçus, sauf ceux du framework.
fn envoi_complet(request: &Request) -> String {
    let mut lignes: Vec<String> = request
        .prisme
        .checked_data()
        .into_iter()
        .flatten()
        .filter(|(nom, _)| nom.as_str() != "csrf_token" && nom.as_str() != "runique_form")
        .map(|(nom, valeur)| format!("{nom} = {valeur}"))
        .collect();
    lignes.sort();
    lignes.join("\n")
}
