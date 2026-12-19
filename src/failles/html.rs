//! Thèmes XSS et CSP : des filtres naïfs, et le navigateur du modérateur.

/// Le défaut de l'épreuve : une liste noire de deux chaînes, en minuscules.
pub fn filtre_naif(commentaire: &str) -> String {
    commentaire.replace("<script>", "").replace("</script>", "")
}

/// La liste noire du niveau 3 : ce qu'elle ne nomme pas passe.
pub fn liste_noire(commentaire: &str) -> Option<&'static str> {
    let texte = commentaire.to_lowercase();
    ["<script", "onerror", "onload", "onclick"]
        .into_iter()
        .find(|interdit| texte.contains(interdit))
}

/// Ce que le navigateur du modérateur exécuterait, ou `None`. Il clique et
/// survole tout : n'importe quel gestionnaire `on…` finit par partir.
pub fn script_execute(html: &str) -> Option<String> {
    balises(html).iter().find_map(Balise::execute)
}

/// Un script venu d'un autre site, que seule une politique ouverte accepte.
pub fn script_distant(html: &str) -> bool {
    balises(html)
        .iter()
        .any(|b| b.nom == "script" && b.attribut("src").is_some_and(est_distante))
}

/// Un script qui porte le nonce attendu par la politique.
pub fn script_avec_nonce(html: &str, nonce: &str) -> bool {
    balises(html)
        .iter()
        .any(|b| b.nom == "script" && b.attribut("nonce") == Some(nonce))
}

/// Une balise `<base>` qui envoie les adresses relatives chez quelqu'un d'autre.
pub fn base_distante(html: &str) -> bool {
    balises(html)
        .iter()
        .any(|b| b.nom == "base" && b.attribut("href").is_some_and(est_distante))
}

fn est_distante(adresse: &str) -> bool {
    super::redirection::hote_externe(adresse).is_some()
}

fn balises(html: &str) -> Vec<Balise> {
    let mut trouvees = Vec::new();
    let mut reste = html;
    while let Some(debut) = reste.find('<') {
        reste = &reste[debut + 1..];
        if let Some(commentaire) = reste.strip_prefix("!--") {
            match commentaire.find("-->") {
                Some(fin) => reste = &commentaire[fin + 3..],
                None => break,
            }
            continue;
        }
        if !reste.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        // Une balise jamais fermée est ignorée par le navigateur.
        let Some((mut balise, suite)) = lire_balise(reste) else {
            break;
        };
        // Le corps d'un script va jusqu'à `</script>` : à l'intérieur, rien
        // n'est une balise. Sans fermeture, le navigateur exécute la suite.
        if balise.nom == "script" {
            match fin_script(suite) {
                Some(fin) => {
                    balise.contenu = suite[..fin].to_string();
                    reste = &suite[fin + "</script>".len()..];
                }
                None => {
                    balise.contenu = suite.to_string();
                    reste = "";
                }
            }
        } else {
            reste = suite;
        }
        trouvees.push(balise);
    }
    trouvees
}

struct Balise {
    nom: String,
    attributs: Vec<(String, String)>,
    /// Le texte entre `<script …>` et `</script>` ; vide pour toute autre balise.
    contenu: String,
}

/// L'indice de `</script>` dans `texte`, la casse ignorée.
fn fin_script(texte: &str) -> Option<usize> {
    let cible = b"</script>";
    texte
        .as_bytes()
        .windows(cible.len())
        .position(|fenetre| fenetre.eq_ignore_ascii_case(cible))
}

impl Balise {
    fn attribut(&self, cherche: &str) -> Option<&str> {
        self.attributs
            .iter()
            .find(|(nom, _)| nom == cherche)
            .map(|(_, valeur)| valeur.as_str())
    }

    fn execute(&self) -> Option<String> {
        if self.nom == "script" {
            // Une vraie injection : un corps ou un `src`, et un `type` que le
            // navigateur exécute. Une balise vide ou inerte ne compte pas.
            let type_executable = self.attribut("type").map_or(true, |t| {
                matches!(
                    t.trim().to_ascii_lowercase().as_str(),
                    "" | "text/javascript" | "application/javascript" | "module"
                )
            });
            let a_corps = !self.contenu.trim().is_empty();
            let a_src = self.attribut("src").is_some_and(|s| !s.trim().is_empty());
            return (type_executable && (a_corps || a_src))
                .then(|| "une balise <script>".to_string());
        }
        self.attributs.iter().find_map(|(nom, valeur)| {
            if nom.len() > 2 && nom.starts_with("on") && !valeur.trim().is_empty() {
                return Some(format!("l'attribut {nom} d'une balise <{}>", self.nom));
            }
            let adresse: String = valeur
                .chars()
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .collect::<String>()
                .to_lowercase();
            (matches!(nom.as_str(), "href" | "src" | "action" | "formaction")
                && adresse.starts_with("javascript:"))
            .then(|| format!("l'adresse javascript: d'une balise <{}>", self.nom))
        })
    }
}

/// Lit une balise à partir de son nom, jusqu'à son `>` compris.
fn lire_balise(texte: &str) -> Option<(Balise, &str)> {
    let separe = |c: char| c.is_whitespace() || c == '/' || c == '>';
    let fin_nom = texte.find(separe)?;
    let nom = texte[..fin_nom].to_lowercase();
    let mut reste = &texte[fin_nom..];
    let mut attributs = Vec::new();
    loop {
        reste = reste.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if let Some(suite) = reste.strip_prefix('>') {
            return Some((
                Balise {
                    nom,
                    attributs,
                    contenu: String::new(),
                },
                suite,
            ));
        }
        // Le premier caractère fait toujours partie du nom, même un `=`.
        let premier = reste.chars().next()?.len_utf8();
        let fin = reste[premier..].find(|c: char| separe(c) || c == '=')? + premier;
        let attribut = reste[..fin].to_lowercase();
        reste = reste[fin..].trim_start();
        let mut valeur = String::new();
        if let Some(apres) = reste.strip_prefix('=') {
            let apres = apres.trim_start();
            match apres.chars().next()? {
                guillemet @ ('"' | '\'') => {
                    let contenu = &apres[1..];
                    let fin = contenu.find(guillemet)?;
                    valeur = contenu[..fin].to_string();
                    reste = &contenu[fin + 1..];
                }
                _ => {
                    let fin = apres.find(|c: char| c.is_whitespace() || c == '>')?;
                    valeur = apres[..fin].to_string();
                    reste = &apres[fin..];
                }
            }
        }
        attributs.push((attribut, valeur));
    }
}

#[cfg(test)]
mod tests {
    use super::{filtre_naif, script_execute};

    #[test]
    fn le_filtre_arrete_l_attaque_evidente_seulement() {
        let passe = |texte: &str| script_execute(&filtre_naif(texte)).is_some();
        assert!(!passe("<script>alert(1)</script>"));
        for attaque in [
            "<ScRiPt>alert(1)</ScRiPt>",
            "<img src=x onerror=alert(1)>",
            "<img src=x onerror=\"alert(1)\">",
            "<svg/onload=alert(1)>",
            "<a href=\" java\nscript:alert(1)\">lien</a>",
            "<script >alert(1)</script>",
            "<scr<script>ipt>alert(1)</script>",
            "texte <b>gras</b> <p onclick='x()'>",
        ] {
            assert!(passe(attaque), "{attaque}");
        }
    }

    #[test]
    fn un_texte_ordinaire_n_execute_rien() {
        for texte in [
            "",
            "Bonjour, 1 < 2 et 3 > 2",
            "<b>gras</b> <a href=\"https://exemple.fr\" title='onerror=x'>lien</a>",
            "<!-- <img src=x onerror=alert(1)> -->",
            "<img src=x onerror=alert(1)",
            "&lt;script&gt;alert(1)&lt;/script&gt;",
            "<img src=x onerror=''>",
            "< script>",
            "<",
            "<é onclick=x>",
        ] {
            assert_eq!(script_execute(texte), None, "{texte}");
        }
    }

    #[test]
    fn le_script_exige_un_corps_executable() {
        // Une balise <script> ne suffit pas : il faut du code à exécuter,
        // par un corps ou un `src`, et un `type` que le navigateur lance.
        for inerte in [
            "<script></script>",
            "<script>",
            "<script>   </script>",
            "<SCRIPT></SCRIPT>",
            "<script type=\"text/plain\">alert(1)</script>",
            "<script type=\"text/template\">alert(1)</script>",
            "<script src=\"\"></script>",
        ] {
            assert_eq!(script_execute(inerte), None, "{inerte}");
        }
        for reel in [
            "<script>alert(1)</script>",
            "<script >var a=1;</script>",
            "<script type=\"module\">x()</script>",
            "<script type=\"text/javascript\">x()</script>",
            "<script src=//exemple.fr/x.js></script>",
            "<script src=\"/local.js\"></script>",
        ] {
            assert!(script_execute(reel).is_some(), "{reel}");
        }
    }
}
