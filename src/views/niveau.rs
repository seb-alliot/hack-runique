//! La page d'un niveau : l'épreuve, le flag, et le signalement au dernier.
use runique::{
    axum::http::header::{COOKIE, SET_COOKIE},
    prelude::*,
};

use super::{introuvable, joueur_connecte, runique_reel, vers};
use crate::{
    catalogue, drapeaux,
    entities::{joueur, niveau, partie, tentative::Suite},
    failles::jeu::{self, Decor, Saisie},
    forms::{FlagForm, SignalementForm},
    progression,
};

#[derive(Serialize)]
struct ChampAffiche {
    nom: &'static str,
    libelle: &'static str,
    genre: &'static str,
    valeur: String,
}

pub async fn niveau(
    Path((slug, numero)): Path<(String, i32)>,
    mut request: Request,
) -> AppResult<Response> {
    let Some(joueur) = joueur_connecte(&request).await? else {
        info!(request.notices => "Connectez-vous : chaque joueur a ses propres flags.");
        return Ok(vers("/connexion"));
    };

    // Récupération
    let niveaux = progression::niveaux(request.db(), Some(&slug)).await?;
    let mut parties = progression::parties(request.db(), joueur.id).await?;
    let trouve = niveaux.iter().find(|n| n.numero == numero);
    let (Some(theme), Some(niveau)) = (catalogue::theme(&slug), trouve) else {
        return Err(introuvable(&request));
    };
    if !progression::accessible(niveau, &niveaux, &parties) {
        info!(request.notices => "Ce niveau s'ouvre avec le flag du précédent.");
        return Ok(vers(&format!("/themes/{slug}")));
    }
    let partie = match parties.remove(&niveau.id) {
        Some(partie) => partie,
        None => progression::commencer(request.db(), joueur.id, niveau.id).await?,
    };

    // Le flag
    let form: FlagForm = request.form("flag");
    let flag_form = match ValidationForm::try_form(form, &request).await {
        Ok(valide) => {
            let mut form = valide.into_form();
            let saisi = form.cleaned::<String>("flag").unwrap_or_default();
            if drapeaux::est_bon(&saisi, joueur.id, &slug, numero, niveau.runique) {
                if progression::reussir(request.db(), &partie, niveau.points).await? {
                    success!(request.notices => format!("Niveau réussi : {} points.", niveau.points));
                }
                let suivant = niveaux.iter().find(|n| n.numero > numero);
                return Ok(match suivant {
                    Some(n) => vers(&format!("/themes/{slug}/{}", n.numero)),
                    None => vers(&format!("/themes/{slug}")),
                });
            }
            erreur(form.forms_mut(), "flag", "Ce n'est pas le bon flag.");
            form
        }
        Err(form) => form,
    };

    // L'épreuve
    let reussie = partie.reussie_le.is_some();
    let mut cookie = None;
    if niveau.runique {
        let essai = runique_reel::jouer(&mut request, &joueur, niveau, partie).await?;
        if let Some(reponse) = essai {
            return Ok(reponse);
        }
        if let Some(reponse) = signaler(&mut request, &joueur, niveau).await? {
            return Ok(reponse);
        }
    } else {
        cookie = niveau_cassable(&mut request, &joueur, niveau, partie).await?;
    }

    let temps = progression::meilleurs_temps(request.db(), niveau.id, joueur.id).await?;
    context_update!(request => {
        "title" => &niveau.titre,
        "theme" => theme,
        "niveau" => niveau,
        "reussie" => &reussie,
        "flag_form" => &flag_form,
        "temps" => &temps,
        "chrono" => &joueur.chrono,
        "code" => theme.fiche(numero).map_or("", |f| f.code),
    });
    let mut reponse = request.render("niveau.html")?;
    if let Some(valeur) = cookie {
        let cookie = format!("epreuve={valeur}; Path=/themes/{slug}/{numero}; SameSite=Lax");
        if let Ok(cookie) = HeaderValue::from_str(&cookie) {
            reponse.headers_mut().append(SET_COOKIE, cookie);
        }
    }
    Ok(reponse)
}

pub fn erreur(form: &mut Forms, champ: &str, message: &str) {
    if let Some(champ) = form.fields.get_mut(champ) {
        champ.set_error(message.to_string());
    }
}

fn entete(request: &Request, nom: &str) -> Option<String> {
    request
        .headers
        .get(nom)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

/// Le cookie `epreuve`, que le joueur est invité à modifier.
fn cookie_epreuve(request: &Request) -> Option<String> {
    request
        .headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|paire| paire.trim().strip_prefix("epreuve=").map(str::to_string))
}

fn decor(joueur: &joueur::Model) -> Decor {
    Decor {
        pseudo: joueur.pseudo.clone(),
        code: drapeaux::nombre("code", joueur.id, 1000) as u16,
        jeton: 10_000 + drapeaux::nombre("jeton", joueur.id, 80_000),
    }
}

/// Joue l'essai envoyé, s'il y en a un. Renvoie le cookie à poser.
async fn niveau_cassable(
    request: &mut Request,
    joueur: &joueur::Model,
    niveau: &niveau::Model,
    partie: partie::Model,
) -> AppResult<Option<String>> {
    let (theme, numero) = (niveau.theme.as_str(), niveau.numero);
    let decor = decor(joueur);
    // Seulement avec un jeton CSRF valide, ou par GET : les scripts des
    // joueurs passent par l'adresse.
    let champs = request
        .prisme
        .checked_data()
        .filter(|recu| recu.contains_key("jouer"))
        .cloned();
    let recu = cookie_epreuve(request);
    let mut cookie = match recu {
        None => jeu::cookie_initial(theme, numero, &decor),
        Some(_) => None,
    };

    let mut sortie = String::new();
    let mut flag = String::new();
    if let Some(champs) = &champs {
        let saisie = Saisie {
            champs: champs.clone(),
            cookie: recu,
            hote_transmis: entete(request, "x-forwarded-host"),
            ip_transmise: jeu::ip_annoncee(
                entete(request, "x-forwarded-for").as_deref(),
                entete(request, "cf-connecting-ip").as_deref(),
            ),
            navigateur: entete(request, "user-agent").unwrap_or_default(),
        };
        let Some(issue) = jeu::jouer(theme, numero, &saisie, &decor) else {
            return Err(introuvable(request));
        };
        let attaque = issue.gagne.then(|| decrire(&saisie));
        progression::compter_essai(request.db(), partie, attaque.as_deref()).await?;
        if issue.gagne {
            flag = drapeaux::flag(joueur.id, theme, numero);
        }
        sortie = issue.sortie;
        cookie = issue.cookie.or(cookie);
    }

    let affiches: Vec<ChampAffiche> = catalogue::theme(theme)
        .and_then(|t| t.fiche(numero))
        .map(|fiche| fiche.champs)
        .unwrap_or_default()
        .iter()
        .map(|champ| ChampAffiche {
            nom: champ.nom,
            libelle: champ.libelle,
            genre: champ.genre,
            valeur: match champs.as_ref().and_then(|recu| recu.get(champ.nom)) {
                // Un champ caché repart de sa valeur d'origine.
                Some(valeur) if champ.genre != "hidden" => valeur.clone(),
                _ => defaut(champ, &decor, theme, numero),
            },
        })
        .collect();
    context_update!(request => {
        "champs" => &affiches,
        "joue" => &champs.is_some(),
        "sortie" => &sortie,
        "flag" => &flag,
    });
    Ok(cookie)
}

fn defaut(champ: &catalogue::Champ, decor: &Decor, theme: &str, numero: i32) -> String {
    match (theme, numero) {
        ("motdepasse", 1) => crate::failles::base64::encoder(decor.pseudo.as_bytes()),
        ("motdepasse", 2) => decor.jeton.to_string(),
        _ => champ.defaut.to_string(),
    }
}

/// L'attaque telle qu'elle sera lue dans l'administration : les champs de
/// l'épreuve et ses en-têtes, jamais le cookie de session.
fn decrire(saisie: &Saisie) -> String {
    let mut lignes: Vec<String> = saisie
        .champs
        .iter()
        .filter(|(nom, _)| nom.as_str() != "jouer" && nom.as_str() != "csrf_token")
        .map(|(nom, valeur)| format!("{nom} = {valeur}"))
        .collect();
    lignes.sort();
    for (nom, valeur) in [
        ("cookie epreuve", &saisie.cookie),
        ("X-Forwarded-Host", &saisie.hote_transmis),
    ] {
        if let Some(valeur) = valeur {
            lignes.push(format!("{nom} : {valeur}"));
        }
    }
    if saisie.navigateur.to_lowercase().contains("bot") {
        lignes.push(format!("User-Agent : {}", saisie.navigateur));
    }
    if lignes.is_empty() {
        lignes.push("X-Forwarded-For modifié".to_string());
    }
    lignes.join("\n")
}

/// Le signalement d'une faille de Runique, lu dans l'administration.
async fn signaler(
    request: &mut Request,
    joueur: &joueur::Model,
    niveau: &niveau::Model,
) -> AppResult<Option<Response>> {
    let form: SignalementForm = request.form("signalement");
    let form = match ValidationForm::try_form(form, request).await {
        Ok(valide) => {
            let recit = valide.cleaned::<String>("recit").unwrap_or_default();
            progression::garder_tentative(
                request.db(),
                joueur.id,
                niveau.id,
                &recit,
                Suite::Signalee,
            )
            .await?;
            success!(request.notices => "Signalement enregistré. L'attaque sera rejouée ; si elle passe, vous aurez le flag.");
            return Ok(Some(vers(&format!(
                "/themes/{}/{}",
                niveau.theme, niveau.numero
            ))));
        }
        Err(form) => form,
    };
    context_update!(request => { "signalement_form" => &form });
    Ok(None)
}
