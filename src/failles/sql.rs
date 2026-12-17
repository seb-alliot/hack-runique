//! Thème SQL : une connexion dont la requête SQL est
//! écrite en collant la saisie dans le texte.
//!
//! Un vrai moteur SQL serait dangereux ici (`ATTACH`, requêtes sans fin…) : la
//! clause `WHERE` est lue par un petit évaluateur, sur trois comptes fictifs.

/// Assez pour toutes les attaques utiles ; borne aussi la récursion.
pub const LONGUEUR_MAX: usize = 200;

pub struct Compte {
    pub id: i64,
    pub pseudo: &'static str,
    pub role: &'static str,
    code: &'static str,
}

const COMPTES: [Compte; 3] = [
    Compte {
        id: 1,
        pseudo: "admin",
        role: "administrateur",
        code: "t7#Qz!90-vL",
    },
    Compte {
        id: 2,
        pseudo: "lea",
        role: "membre",
        code: "m2$Xk?51-pR",
    },
    Compte {
        id: 3,
        pseudo: "invite",
        role: "membre",
        code: "invite",
    },
];

/// Le défaut de l'épreuve : la saisie devient du SQL.
pub fn requete(pseudo: &str, code: &str) -> String {
    format!("SELECT id, pseudo, role FROM comptes WHERE pseudo = '{pseudo}' AND code = '{code}'")
}

/// Le premier compte que `requete(pseudo, code)` renvoie.
pub fn connexion(pseudo: &str, code: &str) -> Result<Option<&'static Compte>, String> {
    if pseudo.chars().count() > LONGUEUR_MAX || code.chars().count() > LONGUEUR_MAX {
        return Err(format!("saisie limitée à {LONGUEUR_MAX} caractères"));
    }
    let texte = requete(pseudo, code);
    let condition = texte.split_once(" WHERE ").map_or("", |(_, suite)| suite);
    let expression = Lecteur::lire(condition)?;
    Ok(COMPTES
        .iter()
        .find(|compte| expression.valeur(compte).est_vraie()))
}

#[derive(Clone, Debug, PartialEq)]
enum Mot {
    Texte(String),
    Nombre(i64),
    Nom(String),
    Signe(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
enum Valeur {
    Texte(String),
    Nombre(i64),
}

impl Valeur {
    fn nombre(&self) -> i64 {
        match self {
            Self::Nombre(n) => *n,
            // Comme SQLite : les chiffres de tête, sinon 0.
            Self::Texte(t) => {
                let chiffres: String = t
                    .trim_start()
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                chiffres.parse().unwrap_or(0)
            }
        }
    }

    fn est_vraie(&self) -> bool {
        self.nombre() != 0
    }
}

enum Expression {
    Constante(Valeur),
    Colonne(Colonne),
    Non(Box<Expression>),
    Et(Box<Expression>, Box<Expression>),
    Ou(Box<Expression>, Box<Expression>),
    Compare(&'static str, Box<Expression>, Box<Expression>),
}

#[derive(Clone, Copy)]
enum Colonne {
    Id,
    Pseudo,
    Role,
    Code,
}

impl Expression {
    fn valeur(&self, compte: &Compte) -> Valeur {
        let booleen = |vrai: bool| Valeur::Nombre(i64::from(vrai));
        match self {
            Self::Constante(valeur) => valeur.clone(),
            Self::Colonne(Colonne::Id) => Valeur::Nombre(compte.id),
            Self::Colonne(Colonne::Pseudo) => Valeur::Texte(compte.pseudo.to_string()),
            Self::Colonne(Colonne::Role) => Valeur::Texte(compte.role.to_string()),
            Self::Colonne(Colonne::Code) => Valeur::Texte(compte.code.to_string()),
            Self::Non(e) => booleen(!e.valeur(compte).est_vraie()),
            Self::Et(a, b) => booleen(a.valeur(compte).est_vraie() && b.valeur(compte).est_vraie()),
            Self::Ou(a, b) => booleen(a.valeur(compte).est_vraie() || b.valeur(compte).est_vraie()),
            Self::Compare(signe, a, b) => {
                let (a, b) = (a.valeur(compte), b.valeur(compte));
                if *signe == "LIKE" {
                    return booleen(ressemble(&en_texte(&a), &en_texte(&b)));
                }
                let ordre = match (&a, &b) {
                    (Valeur::Texte(a), Valeur::Texte(b)) => a.cmp(b),
                    _ => a.nombre().cmp(&b.nombre()),
                };
                booleen(match *signe {
                    "=" => ordre.is_eq(),
                    "<>" => ordre.is_ne(),
                    "<" => ordre.is_lt(),
                    ">" => ordre.is_gt(),
                    "<=" => ordre.is_le(),
                    _ => ordre.is_ge(),
                })
            }
        }
    }
}

fn en_texte(valeur: &Valeur) -> String {
    match valeur {
        Valeur::Texte(t) => t.to_lowercase(),
        Valeur::Nombre(n) => n.to_string(),
    }
}

/// `LIKE` : `%` vaut n'importe quoi, `_` un caractère. Par programmation
/// dynamique : un motif rempli de `%` ne coûte pas plus cher.
fn ressemble(texte: &str, motif: &str) -> bool {
    let texte: Vec<char> = texte.chars().collect();
    let mut atteint = vec![false; texte.len() + 1];
    atteint[0] = true;
    for m in motif.chars() {
        let mut suivant = vec![false; texte.len() + 1];
        suivant[0] = m == '%' && atteint[0];
        for (i, c) in texte.iter().enumerate() {
            suivant[i + 1] = match m {
                '%' => suivant[i] || atteint[i + 1],
                '_' => atteint[i],
                _ => atteint[i] && m == *c,
            };
        }
        atteint = suivant;
    }
    atteint[texte.len()]
}

struct Lecteur {
    mots: Vec<Mot>,
    position: usize,
}

impl Lecteur {
    fn lire(condition: &str) -> Result<Expression, String> {
        let mut lecteur = Self {
            mots: decouper(condition)?,
            position: 0,
        };
        let expression = lecteur.ou()?;
        match lecteur.mots.get(lecteur.position) {
            None => Ok(expression),
            Some(mot) => Err(pres_de(mot)),
        }
    }

    fn suivant(&mut self) -> Option<Mot> {
        let mot = self.mots.get(self.position).cloned();
        self.position += 1;
        mot
    }

    /// Avance si le mot suivant est `attendu`, un mot-clé ou un signe.
    fn accepte(&mut self, attendu: &str) -> bool {
        let trouve = match self.mots.get(self.position) {
            Some(Mot::Nom(nom)) => nom.eq_ignore_ascii_case(attendu),
            Some(Mot::Signe(signe)) => *signe == attendu,
            _ => false,
        };
        if trouve {
            self.position += 1;
        }
        trouve
    }

    fn ou(&mut self) -> Result<Expression, String> {
        let mut gauche = self.et()?;
        while self.accepte("OR") {
            gauche = Expression::Ou(Box::new(gauche), Box::new(self.et()?));
        }
        Ok(gauche)
    }

    fn et(&mut self) -> Result<Expression, String> {
        let mut gauche = self.non()?;
        while self.accepte("AND") {
            gauche = Expression::Et(Box::new(gauche), Box::new(self.non()?));
        }
        Ok(gauche)
    }

    fn non(&mut self) -> Result<Expression, String> {
        if self.accepte("NOT") {
            return Ok(Expression::Non(Box::new(self.non()?)));
        }
        let mut gauche = self.terme()?;
        while let Some(signe) = ["=", "<>", "<=", ">=", "<", ">", "LIKE"]
            .into_iter()
            .find(|signe| self.accepte(signe))
        {
            gauche = Expression::Compare(signe, Box::new(gauche), Box::new(self.terme()?));
        }
        Ok(gauche)
    }

    fn terme(&mut self) -> Result<Expression, String> {
        let Some(mot) = self.suivant() else {
            return Err("erreur de syntaxe : la requête s'arrête trop tôt".to_string());
        };
        let nom = match &mot {
            Mot::Texte(t) => return Ok(Expression::Constante(Valeur::Texte(t.clone()))),
            Mot::Nombre(n) => return Ok(Expression::Constante(Valeur::Nombre(*n))),
            Mot::Signe("(") => {
                let expression = self.ou()?;
                return if self.accepte(")") {
                    Ok(expression)
                } else {
                    Err("erreur de syntaxe : parenthèse jamais fermée".to_string())
                };
            }
            Mot::Signe(_) => return Err(pres_de(&mot)),
            Mot::Nom(nom) => nom.to_lowercase(),
        };
        match nom.as_str() {
            "id" => Ok(Expression::Colonne(Colonne::Id)),
            "pseudo" => Ok(Expression::Colonne(Colonne::Pseudo)),
            "role" => Ok(Expression::Colonne(Colonne::Role)),
            "code" => Ok(Expression::Colonne(Colonne::Code)),
            "true" => Ok(Expression::Constante(Valeur::Nombre(1))),
            "false" => Ok(Expression::Constante(Valeur::Nombre(0))),
            "and" | "or" | "like" => Err(pres_de(&mot)),
            _ => Err(format!("colonne inconnue : {nom}")),
        }
    }
}

fn pres_de(mot: &Mot) -> String {
    let texte = match mot {
        Mot::Texte(t) => format!("'{t}'"),
        Mot::Nombre(n) => n.to_string(),
        Mot::Nom(nom) => {
            if ["union", "order", "group", "limit"]
                .iter()
                .any(|cle| nom.eq_ignore_ascii_case(cle))
            {
                return format!(
                    "{} n'est pas géré par le moteur de cette épreuve",
                    nom.to_uppercase()
                );
            }
            nom.clone()
        }
        Mot::Signe(signe) => (*signe).to_string(),
    };
    format!("erreur de syntaxe près de {texte}")
}

fn decouper(texte: &str) -> Result<Vec<Mot>, String> {
    let lettres: Vec<char> = texte.chars().collect();
    let mut mots = Vec::new();
    let mut i = 0;
    while i < lettres.len() {
        let c = lettres[i];
        let apres = lettres.get(i + 1).copied();
        if c.is_whitespace() {
            i += 1;
        } else if c == '-' && apres == Some('-') || c == '#' {
            // Un commentaire court jusqu'à la fin de la ligne.
            while i < lettres.len() && lettres[i] != '\n' {
                i += 1;
            }
        } else if c == '\'' {
            let mut contenu = String::new();
            i += 1;
            loop {
                match (lettres.get(i), lettres.get(i + 1)) {
                    (Some('\''), Some('\'')) => {
                        contenu.push('\'');
                        i += 2;
                    }
                    (Some('\''), _) => {
                        i += 1;
                        break;
                    }
                    (Some(lettre), _) => {
                        contenu.push(*lettre);
                        i += 1;
                    }
                    (None, _) => {
                        return Err("erreur de syntaxe : apostrophe jamais fermée".to_string());
                    }
                }
            }
            mots.push(Mot::Texte(contenu));
        } else if c.is_ascii_digit() {
            let debut = i;
            while i < lettres.len() && lettres[i].is_ascii_digit() {
                i += 1;
            }
            let chiffres: String = lettres[debut..i].iter().collect();
            mots.push(Mot::Nombre(
                chiffres
                    .parse()
                    .map_err(|_| "nombre trop grand".to_string())?,
            ));
        } else if c.is_alphabetic() || c == '_' {
            let debut = i;
            while i < lettres.len() && (lettres[i].is_alphanumeric() || lettres[i] == '_') {
                i += 1;
            }
            mots.push(Mot::Nom(lettres[debut..i].iter().collect()));
        } else {
            let (signe, longueur) = match (c, apres) {
                ('<', Some('>')) | ('!', Some('=')) => ("<>", 2),
                ('<', Some('=')) => ("<=", 2),
                ('>', Some('=')) => (">=", 2),
                ('|', Some('|')) => ("OR", 2),
                ('&', Some('&')) => ("AND", 2),
                ('=', _) => ("=", 1),
                ('<', _) => ("<", 1),
                ('>', _) => (">", 1),
                ('(', _) => ("(", 1),
                (')', _) => (")", 1),
                (';', _) => return Err("une seule instruction par requête".to_string()),
                _ => return Err(format!("erreur de syntaxe près de {c}")),
            };
            mots.push(Mot::Signe(signe));
            i += longueur;
        }
    }
    Ok(mots)
}

#[cfg(test)]
mod tests {
    use super::{LONGUEUR_MAX, connexion, ressemble};

    fn pseudo_obtenu(pseudo: &str, code: &str) -> Option<&'static str> {
        connexion(pseudo, code).ok().flatten().map(|c| c.pseudo)
    }

    #[test]
    fn une_connexion_ordinaire() {
        assert_eq!(pseudo_obtenu("invite", "invite"), Some("invite"));
        assert_eq!(pseudo_obtenu("admin", "admin"), None);
        assert_eq!(pseudo_obtenu("l''ami", "x"), None);
    }

    #[test]
    fn les_injections_classiques_ouvrent_le_compte_admin() {
        for (pseudo, code) in [
            ("admin' --", ""),
            ("admin'-- ", "x"),
            ("admin'#", "x"),
            ("' OR 1=1 --", ""),
            ("' or '1'='1' --", ""),
            ("x", "' OR '1'='1"),
            ("x", "' OR role LIKE 'admin%"),
            ("' || (id = 1) --", ""),
            ("admin' AND NOT (1 > 2) --", ""),
        ] {
            assert_eq!(
                pseudo_obtenu(pseudo, code),
                Some("admin"),
                "{pseudo} {code}"
            );
        }
    }

    #[test]
    fn le_et_passe_avant_le_ou() {
        // `pseudo = 'lea' OR ('1'='1' AND code = 'x')` : léa seulement.
        assert_eq!(pseudo_obtenu("lea' OR '1'='1", "x"), Some("lea"));
    }

    #[test]
    fn une_requete_cassee_donne_une_erreur() {
        for (pseudo, code) in [
            ("'", ""),
            ("admin'; DROP TABLE comptes --", ""),
            ("' UNION SELECT 1 --", ""),
            ("' OR mot_de_passe = 'x' --", ""),
            ("' OR (1=1 --", ""),
            ("' OR 99999999999999999999 --", ""),
            ("' OR --", ""),
            ("' OR = 1 --", ""),
        ] {
            assert!(connexion(pseudo, code).is_err(), "{pseudo}");
        }
    }

    #[test]
    fn la_saisie_est_bornee() {
        assert!(connexion(&"a".repeat(LONGUEUR_MAX + 1), "").is_err());
        let profonde = format!("' OR {}1", "(".repeat(LONGUEUR_MAX - 6));
        assert!(connexion(&profonde, "").is_err());
        let negations = format!("' OR {}1 --", "NOT ".repeat(45));
        assert!(connexion(&negations, "").is_ok());
    }

    #[test]
    fn like() {
        assert!(ressemble("administrateur", "admin%"));
        assert!(ressemble("lea", "l_a"));
        assert!(ressemble("", "%%"));
        assert!(!ressemble("lea", "l_"));
        assert!(!ressemble("lea", "a%"));
    }
}
