//! Thème Envois : un envoi de fichier décrit par du texte. Rien n'est
//! écrit nulle part.

/// Ce qu'un serveur web exécute ou sert comme une page.
const ACTIVES: [&str; 9] = [
    "php", "phtml", "php5", "html", "htm", "svg", "js", "jsp", "cgi",
];

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Refuse(&'static str),
    Image,
    Execute(String),
}

/// Le défaut du niveau 1 : seul le type annoncé par le client compte.
pub fn type_seul(nom: &str, type_annonce: &str) -> Verdict {
    if !type_annonce.trim().to_lowercase().starts_with("image/") {
        return Verdict::Refuse("le type annoncé n'est pas une image");
    }
    selon_extension(nom)
}

/// Le défaut du niveau 3 : quelques extensions interdites, les autres passent.
pub fn liste_noire(nom: &str) -> Verdict {
    match selon_extension(nom) {
        Verdict::Execute(e) if ["php", "html", "js"].contains(&e.as_str()) => {
            Verdict::Refuse("les fichiers .php, .html et .js sont interdits")
        }
        autre => autre,
    }
}

/// Le défaut du niveau 2 : le type est celui qu'annonce le client, et
/// l'extension est cherchée n'importe où dans le nom.
pub fn verifier(nom: &str, type_annonce: &str) -> Verdict {
    let nom = nom.trim().to_lowercase();
    if !type_annonce.trim().to_lowercase().starts_with("image/") {
        return Verdict::Refuse("le type annoncé n'est pas une image");
    }
    if ![".png", ".jpg", ".gif"].iter().any(|e| nom.contains(e)) {
        return Verdict::Refuse("le nom ne contient ni .png, ni .jpg, ni .gif");
    }
    selon_extension(&nom)
}

fn selon_extension(nom: &str) -> Verdict {
    let nom = nom.trim().to_lowercase();
    match nom.rsplit_once('.') {
        Some((_, extension)) if ACTIVES.contains(&extension) => {
            Verdict::Execute(extension.to_string())
        }
        _ => Verdict::Image,
    }
}

#[cfg(test)]
mod tests {
    use super::{Verdict, verifier};

    #[test]
    fn la_double_extension_passe() {
        assert_eq!(
            verifier("photo.png.php", "image/png"),
            Verdict::Execute("php".to_string())
        );
        assert_eq!(
            verifier("Photo.JPG.HTML ", "IMAGE/JPEG"),
            Verdict::Execute("html".to_string())
        );
    }

    #[test]
    fn les_autres_essais_echouent() {
        assert_eq!(verifier("photo.png", "image/png"), Verdict::Image);
        assert!(matches!(
            verifier("photo.png.php", "application/x-php"),
            Verdict::Refuse(_)
        ));
        assert!(matches!(
            verifier("page.php", "image/png"),
            Verdict::Refuse(_)
        ));
    }
}
