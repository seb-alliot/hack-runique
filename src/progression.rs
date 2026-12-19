//! Joueurs, parties et classements.
use std::collections::HashMap;

use runique::prelude::*;
use sea_orm::{ConnectionTrait, SqlErr};

use crate::{
    catalogue, drapeaux,
    entities::{
        coffre, joueur, niveau, partie,
        tentative::{self, Suite},
    },
};

const ANIMAUX: [&str; 16] = [
    "renard", "loutre", "corbeau", "lynx", "blaireau", "hermine", "faucon", "castor", "mulot",
    "vipere", "chouette", "sanglier", "belette", "heron", "triton", "ecureuil",
];
/// Le coffre que l'on peut lire, et ceux que Runique doit garder fermés.
pub const COFFRE_DEMO: &str = "demo";
const COFFRES_FERMES: [(&str, &str); 3] = [
    ("reserve", "sql"),
    ("direction", "acces"),
    ("forteresse", "admin"),
];
/// Un énoncé devenu faux : l'administration attaquée n'est plus celle du site.
const ENONCE_PERIME: &str = "L'administration de ce site est la vraie, à l'adresse `/administration/`. Le flag est dans le coffre `forteresse`.";
const PLACES: u64 = 50;
/// Au-delà, une saisie est coupée avant d'être enregistrée.
const SAISIE_MAX: usize = 4000;
/// Les tentatives gardées par joueur, par niveau et par suite.
const TENTATIVES_MAX: u64 = 200;

/// Complète la base au démarrage : ce qui existe déjà n'est pas modifié, les
/// textes corrigés dans l'administration restent. Seul `ENONCE_PERIME` change.
pub async fn preparer<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    let connus = niveau::Entity::find().all(db).await?;
    let connu = |theme: &str, numero: i32| {
        connus
            .iter()
            .any(|n| n.theme == theme && n.numero == numero)
    };
    for theme in catalogue::THEMES {
        let perime = connus
            .iter()
            .find(|n| n.theme == theme.slug && n.enonce == ENONCE_PERIME);
        if let Some(perime) = perime {
            let mut ligne: niveau::ActiveModel = perime.clone().into();
            ligne.enonce = Set(theme.defi.to_string());
            ligne.update(db).await?;
        }
        for (rang, fiche) in theme.niveaux.iter().enumerate() {
            let numero = rang as i32 + 1;
            if !connu(theme.slug, numero) {
                niveau::ActiveModel {
                    theme: Set(theme.slug.to_string()),
                    numero: Set(numero),
                    titre: Set(fiche.titre.to_string()),
                    enonce: Set(fiche.enonce.to_string()),
                    indice: Set(fiche.indice.to_string()),
                    points: Set(numero * 100),
                    runique: Set(false),
                    ouvert: Set(true),
                    ..Default::default()
                }
                .insert(db)
                .await?;
            }
        }
        if !theme.defi.is_empty() && !connu(theme.slug, theme.dernier()) {
            niveau::ActiveModel {
                theme: Set(theme.slug.to_string()),
                numero: Set(theme.dernier()),
                titre: Set("Runique".to_string()),
                enonce: Set(theme.defi.to_string()),
                indice: Set("Aucune faille n'a été laissée ici. Si vous en trouvez une, c'est un bug de Runique.".to_string()),
                points: Set(1000),
                runique: Set(true),
                ouvert: Set(true),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
    }

    let coffres = coffre::Entity::find().all(db).await?;
    let mut attendus = vec![(COFFRE_DEMO, "Rien à cacher ici.".to_string(), true)];
    for (nom, theme) in COFFRES_FERMES {
        attendus.push((nom, drapeaux::flag_commun(theme), false));
    }
    for (nom, secret, ouvert) in attendus {
        match coffres.iter().find(|c| c.nom == nom) {
            Some(c) if c.secret == secret => {}
            // `HACK_FLAG_KEY` a changé : le flag rangé suit.
            Some(c) => {
                let mut ligne: coffre::ActiveModel = c.clone().into();
                ligne.secret = Set(secret);
                ligne.update(db).await?;
            }
            None => {
                coffre::ActiveModel {
                    nom: Set(nom.to_string()),
                    secret: Set(secret),
                    ouvert: Set(ouvert),
                    ..Default::default()
                }
                .insert(db)
                .await?;
            }
        }
    }
    Ok(())
}

fn doublon(erreur: &DbErr) -> bool {
    matches!(erreur.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
}

/// Le joueur d'un compte, créé avec un pseudo tiré au sort s'il n'existe pas.
pub async fn joueur_du_compte(db: &ADb, compte: Pk) -> Result<joueur::Model, DbErr> {
    let mut dernier_refus = None;
    // Un pseudo déjà pris, ou la même création dans un autre onglet : on relit.
    for _ in 0..5 {
        if let Some(joueur) = search!(joueur::Entity => CompteId eq compte)
            .first(db)
            .await?
        {
            return Ok(joueur);
        }
        let hasard = Uuid::new_v4().as_u128();
        let animal = ANIMAUX[(hasard % 16) as usize];
        let nouveau = joueur::ActiveModel {
            compte_id: Set(compte),
            pseudo: Set(format!("{animal}-{:05}", (hasard >> 8) % 100_000)),
            au_classement: Set(true),
            chrono: Set(false),
            ..Default::default()
        };
        match nouveau.insert(db).await {
            Ok(joueur) => return Ok(joueur),
            Err(e) if doublon(&e) => dernier_refus = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(dernier_refus.unwrap_or_else(|| DbErr::Custom("joueur introuvable".into())))
}

/// Les niveaux ouverts d'un thème, ou de tous, dans l'ordre.
pub async fn niveaux(db: &ADb, theme: Option<&str>) -> Result<Vec<niveau::Model>, DbErr> {
    let requete = search!(niveau::Entity => Ouvert eq true).order_by_asc(niveau::Column::Numero);
    match theme {
        Some(theme) => {
            requete
                .filter(niveau::Column::Theme.eq(theme))
                .all(db)
                .await
        }
        None => requete.all(db).await,
    }
}

/// Les parties d'un joueur, par niveau.
pub async fn parties(db: &ADb, joueur: Pk) -> Result<HashMap<Pk, partie::Model>, DbErr> {
    let lignes = search!(partie::Entity => JoueurId eq joueur)
        .all(db)
        .await?;
    Ok(lignes.into_iter().map(|p| (p.niveau_id, p)).collect())
}

/// Un niveau s'ouvre quand tous ceux d'avant, dans son thème, sont réussis.
pub fn accessible(
    niveau: &niveau::Model,
    du_theme: &[niveau::Model],
    parties: &HashMap<Pk, partie::Model>,
) -> bool {
    du_theme
        .iter()
        .filter(|n| n.numero < niveau.numero)
        .all(|n| parties.get(&n.id).is_some_and(|p| p.reussie_le.is_some()))
}

/// La partie en cours, commencée à la première ouverture : le chrono part là.
pub async fn commencer(db: &ADb, joueur: Pk, niveau: Pk) -> Result<partie::Model, DbErr> {
    let nouvelle = partie::ActiveModel {
        joueur_id: Set(joueur),
        niveau_id: Set(niveau),
        commencee_le: Set(Utc::now().naive_utc()),
        essais: Set(0),
        points: Set(0),
        ..Default::default()
    };
    match nouvelle.insert(db).await {
        Ok(partie) => Ok(partie),
        // Ouvert au même moment dans un autre onglet.
        Err(e) if doublon(&e) => search!(partie::Entity => JoueurId eq joueur, NiveauId eq niveau)
            .first(db)
            .await?
            .ok_or(e),
        Err(e) => Err(e),
    }
}

pub fn couper(saisie: &str) -> String {
    saisie.chars().take(SAISIE_MAX).collect()
}

/// Compte un essai ; garde la première attaque qui passe.
pub async fn compter_essai(
    db: &ADb,
    partie: partie::Model,
    attaque: Option<&str>,
) -> Result<partie::Model, DbErr> {
    if partie.reussie_le.is_some() {
        return Ok(partie);
    }
    let essais = partie.essais.saturating_add(1);
    let deja = partie.attaque.is_some();
    let mut ligne: partie::ActiveModel = partie.into();
    ligne.essais = Set(essais);
    if let Some(attaque) = attaque
        && !deja
    {
        ligne.attaque = Set(Some(couper(attaque)));
    }
    ligne.update(db).await
}

/// Le bon flag est donné : points et durée. `false` : c'était déjà fait.
pub async fn reussir(db: &ADb, partie: &partie::Model, points: i32) -> Result<bool, DbErr> {
    use sea_orm::sea_query::Expr;

    let maintenant = Utc::now().naive_utc();
    let duree = (maintenant - partie.commencee_le).num_seconds().max(0);
    // La condition est dans l'écriture : deux envois simultanés ne comptent
    // qu'une fois.
    let ecrit = partie::Entity::update_many()
        .col_expr(partie::Column::ReussieLe, Expr::value(maintenant))
        .col_expr(
            partie::Column::Duree,
            Expr::value(i32::try_from(duree).unwrap_or(i32::MAX)),
        )
        .col_expr(partie::Column::Points, Expr::value(points))
        .filter(partie::Column::Id.eq(partie.id))
        .filter(partie::Column::ReussieLe.is_null())
        .exec(db)
        .await?;
    Ok(ecrit.rows_affected == 1)
}

/// Garde une attaque contre un niveau protégé par Runique. Les plus anciennes
/// s'effacent, suite par suite : des ratées n'effacent pas une réussite.
pub async fn garder_tentative(
    db: &ADb,
    joueur: Pk,
    niveau: Pk,
    saisie: &str,
    suite: Suite,
) -> Result<(), DbErr> {
    let saisie = couper(saisie);
    tentative::ActiveModel {
        joueur_id: Set(joueur),
        niveau_id: Set(niveau),
        saisie: Set(if saisie.is_empty() {
            "(vide)".to_string()
        } else {
            saisie
        }),
        suite: Set(suite.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let de_trop = search!(tentative::Entity => JoueurId eq joueur, NiveauId eq niveau)
        .filter(tentative::Column::Suite.eq(suite.clone()))
        .order_by_desc(tentative::Column::Id)
        .offset(TENTATIVES_MAX)
        .first(db)
        .await?;
    if let Some(de_trop) = de_trop {
        tentative::Entity::delete_many()
            .filter(tentative::Column::JoueurId.eq(joueur))
            .filter(tentative::Column::NiveauId.eq(niveau))
            .filter(tentative::Column::Suite.eq(suite))
            .filter(tentative::Column::Id.lte(de_trop.id))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// Note le passage du joueur : un compte abandonné finit par être supprimé.
pub async fn noter_connexion(db: &ADb, joueur: Pk) -> Result<(), DbErr> {
    use sea_orm::sea_query::Expr;

    joueur::Entity::update_many()
        .col_expr(
            joueur::Column::DerniereConnexion,
            Expr::value(Utc::now().naive_utc()),
        )
        .filter(joueur::Column::Id.eq(joueur))
        .exec(db)
        .await?;
    Ok(())
}

#[derive(Serialize)]
pub struct Place {
    pub rang: usize,
    pub pseudo: String,
    pub points: i64,
    pub reussis: i64,
    pub moi: bool,
}

/// Le classement aux points ; à égalité, le premier arrivé passe devant.
pub async fn classement(db: &ADb, moi: Option<Pk>) -> Result<Vec<Place>, DbErr> {
    let caches: Vec<Pk> = search!(joueur::Entity => AuClassement eq false)
        .all(db)
        .await?
        .into_iter()
        .map(|j| j.id)
        .collect();
    let totaux: Vec<(Pk, i64, i64)> = partie::Entity::find()
        .select_only()
        .column(partie::Column::JoueurId)
        .column_as(partie::Column::Points.sum(), "total")
        .column_as(partie::Column::Id.count(), "reussis")
        .filter(partie::Column::ReussieLe.is_not_null())
        .filter(partie::Column::JoueurId.is_not_in(caches))
        .group_by(partie::Column::JoueurId)
        .order_by_desc(partie::Column::Points.sum())
        .order_by_asc(partie::Column::ReussieLe.max())
        .limit(PLACES)
        .into_tuple()
        .all(db)
        .await?;
    let pseudos = pseudos(db, totaux.iter().map(|(id, _, _)| *id).collect()).await?;
    Ok(totaux
        .into_iter()
        .enumerate()
        .map(|(rang, (id, points, reussis))| Place {
            rang: rang + 1,
            pseudo: pseudos.get(&id).cloned().unwrap_or_default(),
            points,
            reussis,
            moi: moi == Some(id),
        })
        .collect())
}

#[derive(Serialize)]
pub struct Temps {
    pub rang: usize,
    pub pseudo: String,
    pub duree: String,
    pub essais: i32,
    pub moi: bool,
}

/// Les meilleurs temps d'un niveau, parmi ceux qui ont activé le chrono.
pub async fn meilleurs_temps(db: &ADb, niveau: Pk, moi: Pk) -> Result<Vec<Temps>, DbErr> {
    let inscrits: HashMap<Pk, String> =
        search!(joueur::Entity => Chrono eq true, AuClassement eq true)
            .all(db)
            .await?
            .into_iter()
            .map(|j| (j.id, j.pseudo))
            .collect();
    let lignes = search!(partie::Entity => NiveauId eq niveau)
        .filter(partie::Column::ReussieLe.is_not_null())
        .filter(partie::Column::JoueurId.is_in(inscrits.keys().copied()))
        .order_by_asc(partie::Column::Duree)
        .limit(10)
        .all(db)
        .await?;
    Ok(lignes
        .into_iter()
        .enumerate()
        .map(|(rang, p)| Temps {
            rang: rang + 1,
            pseudo: inscrits.get(&p.joueur_id).cloned().unwrap_or_default(),
            duree: en_clair(p.duree.unwrap_or_default()),
            essais: p.essais,
            moi: p.joueur_id == moi,
        })
        .collect())
}

async fn pseudos(db: &ADb, ids: Vec<Pk>) -> Result<HashMap<Pk, String>, DbErr> {
    Ok(search!(joueur::Entity => Id in (ids))
        .all(db)
        .await?
        .into_iter()
        .map(|j| (j.id, j.pseudo))
        .collect())
}

/// `3725` secondes : `1 h 02 min 05 s`.
pub fn en_clair(secondes: i32) -> String {
    let (h, m, s) = (secondes / 3600, secondes / 60 % 60, secondes % 60);
    if h > 0 {
        format!("{h} h {m:02} min {s:02} s")
    } else if m > 0 {
        format!("{m} min {s:02} s")
    } else {
        format!("{s} s")
    }
}

#[cfg(test)]
mod tests {
    use super::en_clair;

    #[test]
    fn une_duree_se_lit() {
        assert_eq!(en_clair(8), "8 s");
        assert_eq!(en_clair(125), "2 min 05 s");
        assert_eq!(en_clair(3725), "1 h 02 min 05 s");
    }
}
