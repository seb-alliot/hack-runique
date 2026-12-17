//! Les bibliothèques du site, pour la page Technologies. Les versions viennent
//! de `Cargo.lock` : ce sont celles du binaire.
use std::sync::LazyLock;

use serde::Serialize;

const VERROU: &str = include_str!("../Cargo.lock");

/// Le choix de qui ne sait pas d'où vient la faille.
pub const INCONNUE: &str = "Je ne sais pas";

#[derive(Serialize)]
pub struct Techno {
    nom: &'static str,
    version: &'static str,
    role: &'static str,
    depot: String,
}

impl Techno {
    /// `axum 0.8.9` : la version est enregistrée avec le signalement.
    pub fn avec_version(&self) -> String {
        format!("{} {}", self.nom, self.version)
    }
}

/// Nom dans `Cargo.lock`, rôle, dépôt GitHub.
const LISTE: &[(&str, &str, &str)] = &[
    ("runique", "Le framework du site", "seb-alliot/runique"),
    ("axum", "Routes et lecture des requêtes", "tokio-rs/axum"),
    ("tokio", "Exécution asynchrone et réseau", "tokio-rs/tokio"),
    ("hyper", "Protocole HTTP", "hyperium/hyper"),
    (
        "tower-http",
        "Fichiers servis, compression, CORS",
        "tower-rs/tower-http",
    ),
    ("tower-sessions", "Sessions", "maxcountryman/tower-sessions"),
    ("multer", "Lecture des fichiers envoyés", "rwf2/multer"),
    ("image", "Contrôle des images envoyées", "image-rs/image"),
    ("tera", "Gabarits et échappement du HTML", "Keats/tera"),
    ("ammonia", "Nettoyage du HTML", "rust-ammonia/ammonia"),
    (
        "pulldown-cmark",
        "Markdown",
        "pulldown-cmark/pulldown-cmark",
    ),
    ("sea-orm", "ORM", "SeaQL/sea-orm"),
    ("sqlx", "Accès à la base", "transact-rs/sqlx"),
    (
        "libsqlite3-sys",
        "SQLite, compilé avec le site",
        "rusqlite/rusqlite",
    ),
    (
        "argon2",
        "Hachage des mots de passe",
        "RustCrypto/password-hashes",
    ),
    (
        "chacha20poly1305",
        "Chiffrement des sessions",
        "RustCrypto/AEADs",
    ),
    ("lettre", "Envoi des courriels", "lettre/lettre"),
];

pub static TECHNOS: LazyLock<Vec<Techno>> = LazyLock::new(|| {
    LISTE
        .iter()
        .map(|(nom, role, projet)| Techno {
            nom,
            version: version(nom).unwrap_or_default(),
            role,
            depot: format!("https://github.com/{projet}"),
        })
        .collect()
});

/// Dans `Cargo.lock`, la ligne `version` suit toujours la ligne `name`.
fn version(nom: &str) -> Option<&'static str> {
    let mut lignes = VERROU.lines();
    lignes.find(|ligne| {
        ligne
            .strip_prefix("name = \"")
            .and_then(|reste| reste.strip_suffix('"'))
            == Some(nom)
    })?;
    lignes
        .next()?
        .strip_prefix("version = \"")?
        .strip_suffix('"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_techno_a_sa_version() {
        for techno in TECHNOS.iter() {
            assert!(!techno.version.is_empty(), "{} absent", techno.nom);
            assert!(
                techno.avec_version().len() <= 60,
                "{} trop long",
                techno.nom
            );
        }
    }

    #[test]
    fn nom_exact_seulement() {
        assert_eq!(version("axu"), None);
    }
}
