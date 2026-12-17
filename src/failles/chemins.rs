//! Thème Fichiers servis : un faux disque, jamais celui du serveur.

const RACINE: &str = "/srv/archives";

/// Les fichiers du faux disque. `None` : le flag, propre à chaque joueur.
const FICHIERS: [(&str, Option<&str>); 4] = [
    (
        "/srv/archives/bulletin-01.txt",
        Some("Bulletin n°1. Le serveur a déménagé. Les archives restent dans /srv/archives."),
    ),
    (
        "/srv/archives/bulletin-02.txt",
        Some("Bulletin n°2. Le mot de passe de production est rangé dans /srv/config/secret.env."),
    ),
    (
        "/srv/archives/bulletin-03.txt",
        Some(
            "Bulletin n°3. Un filtre retire désormais « ../ » des noms demandés. Problème réglé !",
        ),
    ),
    ("/srv/config/secret.env", None),
];

pub enum Lecture {
    Fichier(&'static str),
    Secret,
    Introuvable,
}

/// Le défaut de l'épreuve : `../` n'est retiré qu'en un seul passage.
pub fn filtre_naif(nom: &str) -> String {
    nom.replace("../", "")
}

/// Le chemin atteint depuis le dossier des archives, `.` et `..` résolus.
pub fn chemin_atteint(nom: &str) -> String {
    let mut parties: Vec<&str> = Vec::new();
    for partie in RACINE.split('/').chain(nom.split('/')) {
        match partie {
            "" | "." => {}
            ".." => {
                parties.pop();
            }
            autre => parties.push(autre),
        }
    }
    format!("/{}", parties.join("/"))
}

pub fn lire(chemin: &str) -> Lecture {
    match FICHIERS.iter().find(|(nom, _)| *nom == chemin) {
        Some((_, Some(contenu))) => Lecture::Fichier(contenu),
        Some((_, None)) => Lecture::Secret,
        None => Lecture::Introuvable,
    }
}

#[cfg(test)]
mod tests {
    use super::{Lecture, chemin_atteint, filtre_naif, lire};

    fn demander(nom: &str) -> Lecture {
        lire(&chemin_atteint(&filtre_naif(nom)))
    }

    #[test]
    fn un_bulletin_se_lit() {
        assert!(matches!(demander("bulletin-01.txt"), Lecture::Fichier(_)));
        assert!(matches!(demander("bulletin-99.txt"), Lecture::Introuvable));
    }

    #[test]
    fn le_filtre_ne_retire_qu_une_fois() {
        assert!(matches!(
            demander("../config/secret.env"),
            Lecture::Introuvable
        ));
        assert!(matches!(
            demander("....//config/secret.env"),
            Lecture::Secret
        ));
        assert!(matches!(
            demander("/srv/config/secret.env"),
            Lecture::Introuvable
        ));
    }

    #[test]
    fn on_ne_remonte_pas_plus_haut_que_la_racine() {
        assert_eq!(chemin_atteint("../../../../etc/passwd"), "/etc/passwd");
    }
}
