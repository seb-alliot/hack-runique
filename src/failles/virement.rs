//! Thème CSRF : la trésorière, connectée à sa banque, ouvre le
//! lien qu'on lui envoie.
use super::url::chemin_et_parametres;

const CHEMIN: &str = "/banque/virement";
const PLAFOND: u32 = 5000;

#[derive(Debug, PartialEq)]
pub struct Virement {
    pub vers: String,
    pub montant: u32,
}

/// Le virement que déclenche l'ouverture de `adresse`. Le défaut de l'épreuve :
/// un simple GET suffit, rien ne prouve que la demande vient de la banque.
pub fn ouvrir_lien(adresse: &str) -> Result<Virement, String> {
    let (chemin, parametres) = chemin_et_parametres(adresse);
    if chemin.trim_end_matches('/') != CHEMIN {
        return Err(format!("La page {chemin} s'ouvre, il ne se passe rien."));
    }
    let valeur = |cherche: &str| {
        parametres
            .iter()
            .find(|(nom, _)| nom == cherche)
            .map(|(_, valeur)| valeur.trim())
            .filter(|valeur| !valeur.is_empty())
    };
    let vers = valeur("vers").ok_or("La banque répond : destinataire manquant (vers).")?;
    let montant = valeur("montant").ok_or("La banque répond : montant manquant (montant).")?;
    match montant.parse::<u32>() {
        Ok(montant @ 1..=PLAFOND) => Ok(Virement {
            vers: vers.to_string(),
            montant,
        }),
        _ => Err(format!(
            "La banque répond : montant refusé, un entier de 1 à {PLAFOND} est attendu."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{Virement, ouvrir_lien};

    #[test]
    fn le_lien_complet_declenche_le_virement() {
        assert_eq!(
            ouvrir_lien("https://banque.example/banque/virement?montant=100&vers=l%C3%A9a"),
            Ok(Virement {
                vers: "léa".to_string(),
                montant: 100
            })
        );
    }

    #[test]
    fn les_autres_liens_ne_font_rien() {
        for lien in [
            "",
            "/",
            "/banque/virement",
            "/banque/virement?vers=moi",
            "/banque/virement?vers=moi&montant=0",
            "/banque/virement?vers=moi&montant=5001",
            "/banque/virement?vers=moi&montant=-3",
            "/banque/virement?vers=&montant=10",
        ] {
            assert!(ouvrir_lien(lien).is_err(), "{lien}");
        }
    }
}
