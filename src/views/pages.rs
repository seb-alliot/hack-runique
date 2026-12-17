//! Les pages sans épreuve : accueil, thèmes, classement, technologies, coffre.
use std::collections::HashMap;

use runique::{auth::Rang, prelude::*};

use super::{introuvable, joueur_connecte, vers};
use crate::{
    catalogue::{self, THEMES, Theme},
    entities::{coffre, niveau, partie, signalement},
    forms::FailleForm,
    progression,
    technos::TECHNOS,
};

#[derive(Serialize)]
struct CarteTheme {
    theme: &'static Theme,
    reussis: usize,
    total: usize,
}

#[derive(Serialize)]
struct CarteNiveau {
    numero: i32,
    titre: String,
    points: i32,
    runique: bool,
    ouvert: bool,
    reussi: bool,
    duree: String,
}

fn cartes_themes(
    niveaux: &[niveau::Model],
    parties: &HashMap<Pk, partie::Model>,
) -> Vec<CarteTheme> {
    THEMES
        .iter()
        .map(|theme| {
            let siens: Vec<_> = niveaux.iter().filter(|n| n.theme == theme.slug).collect();
            CarteTheme {
                theme,
                reussis: siens
                    .iter()
                    .filter(|n| parties.get(&n.id).is_some_and(|p| p.reussie_le.is_some()))
                    .count(),
                total: siens.len(),
            }
        })
        .collect()
}

async fn parties_du_visiteur(
    request: &Request,
) -> AppResult<(Option<Pk>, HashMap<Pk, partie::Model>)> {
    Ok(match joueur_connecte(request).await? {
        Some(joueur) => (
            Some(joueur.id),
            progression::parties(&request.engine.db, joueur.id).await?,
        ),
        None => (None, HashMap::new()),
    })
}

pub async fn accueil(mut request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    let (moi, parties) = parties_du_visiteur(&request).await?;
    let niveaux = progression::niveaux(&db, None).await?;
    let mut places = progression::classement(&db, moi).await?;
    places.truncate(5);
    context_update!(request => {
        "title" => "hack-runique",
        "themes" => &cartes_themes(&niveaux, &parties),
        "nb_niveaux" => &niveaux.len(),
        "places" => &places,
    });
    request.render("index.html")
}

pub async fn themes(mut request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    let (_, parties) = parties_du_visiteur(&request).await?;
    let niveaux = progression::niveaux(&db, None).await?;
    context_update!(request => {
        "title" => "Thèmes",
        "themes" => &cartes_themes(&niveaux, &parties),
    });
    request.render("themes.html")
}

pub async fn theme(Path(slug): Path<String>, mut request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    let Some(theme) = catalogue::theme(&slug) else {
        return Err(introuvable(&request));
    };
    let (_, parties) = parties_du_visiteur(&request).await?;
    let niveaux = progression::niveaux(&db, Some(theme.slug)).await?;
    let cartes: Vec<CarteNiveau> = niveaux
        .iter()
        .map(|n| {
            let partie = parties.get(&n.id).filter(|p| p.reussie_le.is_some());
            CarteNiveau {
                numero: n.numero,
                titre: n.titre.clone(),
                points: n.points,
                runique: n.runique,
                ouvert: progression::accessible(n, &niveaux, &parties),
                reussi: partie.is_some(),
                duree: partie
                    .and_then(|p| p.duree)
                    .map(progression::en_clair)
                    .unwrap_or_default(),
            }
        })
        .collect();
    context_update!(request => {
        "title" => theme.titre,
        "theme" => theme,
        "niveaux" => &cartes,
    });
    request.render("theme.html")
}

pub async fn classement(mut request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    let moi = joueur_connecte(&request).await?.map(|j| j.id);
    let places = progression::classement(&db, moi).await?;
    context_update!(request => {
        "title" => "Classement",
        "places" => &places,
    });
    request.render("classement.html")
}

pub async fn regles(mut request: Request) -> AppResult<Response> {
    context_update!(request => { "title" => "Règles" });
    request.render("regles.html")
}

pub async fn confidentialite(mut request: Request) -> AppResult<Response> {
    context_update!(request => { "title" => "Confidentialité" });
    request.render("confidentialite.html")
}

pub async fn mentions(mut request: Request) -> AppResult<Response> {
    context_update!(request => { "title" => "Mentions légales" });
    request.render("mentions.html")
}

/// Les technologies du site et, pour un joueur connecté, le signalement d'une
/// faille.
pub async fn technologies(mut request: Request) -> AppResult<Response> {
    if let Some(joueur) = joueur_connecte(&request).await? {
        let form: FailleForm = request.form("faille");
        match ValidationForm::try_form(form, &request).await {
            Ok(valide) => {
                signalement::ActiveModel {
                    joueur_id: Set(Some(joueur.id)),
                    techno: Set(valide.cleaned::<String>("techno").unwrap_or_default()),
                    recit: Set(valide.cleaned::<String>("recit").unwrap_or_default()),
                    ..Default::default()
                }
                .insert(&request.engine.db)
                .await?;
                success!(request.notices => "Signalement enregistré. Merci.");
                return Ok(vers("/technologies"));
            }
            Err(form) => context_update!(request => { "faille_form" => &form }),
        }
    }
    context_update!(request => {
        "title" => "Technologies",
        "technos" => &*TECHNOS,
    });
    request.render("technos.html")
}

/// La cible du thème Accès. Un coffre fermé répond comme un coffre absent,
/// sauf à un superutilisateur.
pub async fn coffre(Path(nom): Path<String>, mut request: Request) -> AppResult<Response> {
    let db = request.engine.db.clone();
    let superutilisateur = request
        .user
        .as_ref()
        .is_some_and(|compte| matches!(compte.rang, Rang::Superuser));
    let trouve = if superutilisateur {
        search!(coffre::Entity => Nom eq nom.as_str())
            .first(&db)
            .await?
    } else {
        search!(coffre::Entity => Nom eq nom.as_str(), Ouvert eq true)
            .first(&db)
            .await?
    };
    let Some(coffre) = trouve else {
        return Err(introuvable(&request));
    };
    context_update!(request => {
        "title" => "Coffre",
        "coffre" => &coffre,
    });
    request.render("coffre.html")
}
