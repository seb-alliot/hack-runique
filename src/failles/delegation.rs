//! Thème Délégation : des groupes, leurs responsables et les droits qu'ils
//! donnent. Chaque fonction rend le succès de l'attaque et la réponse.

/// Niveau 1. Le défaut de l'épreuve : on vérifie que le joueur est responsable
/// du groupe, jamais qu'il a lui-même le droit qu'il donne.
pub fn donner(droit: &str) -> (bool, String) {
    let droit = droit.trim().to_lowercase();
    let (table, action) = droit.split_once(':').unwrap_or_default();
    if !["articles", "comptes"].contains(&table)
        || !["lire", "modifier", "supprimer"].contains(&action)
    {
        return (false, "Droit inconnu.".to_string());
    }
    let donne = format!("Le groupe relecture a reçu le droit {droit}.");
    if droit == "comptes:lire" {
        (
            true,
            format!("{donne}\nVous en êtes membre : la liste des comptes s'ouvre."),
        )
    } else {
        (
            false,
            format!("{donne}\nLa liste des comptes reste fermée."),
        )
    }
}

/// Niveau 2. Le défaut de l'épreuve : le propriétaire de l'article est celui
/// que la page annonce, pas celui de la base.
pub fn modifier_article(article: &str, proprietaire: &str, joueur: &str) -> (bool, String) {
    let article = article.trim();
    if !["7", "12"].contains(&article) {
        return (false, "Cet article n'existe pas.".to_string());
    }
    let proprietaire = proprietaire.trim();
    if proprietaire != joueur {
        return (
            false,
            format!("Refusé : l'article {article} est à « {proprietaire} », pas à vous."),
        );
    }
    if article == "7" {
        (true, "Article 7 de directrice modifié.".to_string())
    } else {
        (false, "Article 12 modifié : c'est le vôtre.".to_string())
    }
}

/// Niveau 3. Le défaut de l'épreuve : la colonne `prime` est retirée de la
/// page, pas de ce que le serveur écrit.
pub fn modifier_fiche(bureau: &str, prime: Option<&str>) -> (bool, String) {
    let prime = prime.and_then(|p| p.trim().parse::<u32>().ok());
    let montant = prime.unwrap_or(0);
    (
        montant >= 1000,
        format!(
            "Fiche enregistrée : bureau « {} », prime {montant}.",
            bureau.trim()
        ),
    )
}

/// Niveau 4. Le défaut de l'épreuve : le joueur reste responsable de son
/// groupe après avoir perdu son rang, et le groupe garde ses droits.
pub fn ajouter_membre(groupe: &str, membre: &str, joueur: &str) -> (bool, String) {
    let membre = membre.trim();
    match groupe.trim().to_lowercase().as_str() {
        "accueil" => (
            false,
            "Refusé : le responsable du groupe accueil est lea.".to_string(),
        ),
        "archives" if membre.is_empty() => (false, "Aucun membre indiqué.".to_string()),
        "archives" if membre == joueur => (
            true,
            "Vous voilà membre du groupe archives. Le coffre s'ouvre.".to_string(),
        ),
        "archives" => (
            false,
            format!("« {membre} » rejoint le groupe archives et peut lire le coffre. Pas vous."),
        ),
        _ => (false, "Ce groupe n'existe pas.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{ajouter_membre, donner, modifier_article, modifier_fiche};

    #[test]
    fn seul_le_droit_de_lire_les_comptes_compte() {
        assert!(donner(" Comptes:Lire ").0);
        for droit in [
            "",
            ":",
            "comptes",
            "comptes:modifier",
            "articles:lire",
            "coffre:lire",
        ] {
            assert!(!donner(droit).0, "{droit}");
        }
    }

    #[test]
    fn le_proprietaire_annonce_est_cru() {
        assert!(modifier_article("7", "lynx-3", "lynx-3").0);
        assert!(!modifier_article("7", "directrice", "lynx-3").0);
        assert!(!modifier_article("12", "lynx-3", "lynx-3").0);
        assert!(!modifier_article("8", "lynx-3", "lynx-3").0);
    }

    #[test]
    fn la_colonne_retiree_de_la_page_est_ecrite() {
        assert!(modifier_fiche("204", Some("1000")).0);
        for prime in [None, Some(""), Some("999"), Some("-5000"), Some("beaucoup")] {
            assert!(!modifier_fiche("204", prime).0, "{prime:?}");
        }
    }

    #[test]
    fn l_ancien_responsable_se_rend_son_acces() {
        assert!(ajouter_membre("archives", "lynx-3", "lynx-3").0);
        for (groupe, membre) in [
            ("accueil", "lynx-3"),
            ("archives", "lea"),
            ("archives", ""),
            ("direction", "lynx-3"),
        ] {
            assert!(
                !ajouter_membre(groupe, membre, "lynx-3").0,
                "{groupe} {membre}"
            );
        }
    }
}
