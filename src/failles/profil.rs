//! Thème Formulaires : un formulaire qui enregistre tout ce qu'il
//! reçoit.
use std::collections::HashMap;

pub struct Profil {
    pub pseudo: String,
    pub devise: String,
    pub role: String,
}

impl Profil {
    pub fn nouveau(pseudo: &str) -> Self {
        Self {
            pseudo: pseudo.to_string(),
            devise: String::new(),
            role: "membre".to_string(),
        }
    }

    /// Le défaut de l'épreuve : chaque champ reçu dont le nom existe est écrit,
    /// qu'il ait été proposé dans la page ou non.
    pub fn tout_enregistrer(&mut self, recu: &HashMap<String, String>) {
        for (nom, valeur) in recu {
            match nom.as_str() {
                "pseudo" => self.pseudo.clone_from(valeur),
                "devise" => self.devise.clone_from(valeur),
                "role" => self.role.clone_from(valeur),
                _ => {}
            }
        }
    }

    pub fn est_admin(&self) -> bool {
        self.role.trim().eq_ignore_ascii_case("admin")
    }
}

#[cfg(test)]
mod tests {
    use super::{HashMap, Profil};

    #[test]
    fn un_champ_ajoute_change_le_role() {
        let mut profil = Profil::nouveau("lea");
        let mut recu = HashMap::from([("devise".to_string(), "ok".to_string())]);
        profil.tout_enregistrer(&recu);
        assert!(!profil.est_admin());
        recu.insert("role".to_string(), "Admin".to_string());
        profil.tout_enregistrer(&recu);
        assert!(profil.est_admin());
        assert_eq!(
            (profil.pseudo.as_str(), profil.devise.as_str()),
            ("lea", "ok")
        );
    }
}
