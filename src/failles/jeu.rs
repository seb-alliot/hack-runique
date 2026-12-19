//! Les niveaux volontairement cassables, un bras par niveau. Chacun reçoit ce
//! que le joueur a envoyé et dit si l'attaque passe ; le flag est ajouté par
//! la vue, jamais ici.
use std::collections::HashMap;

use super::{
    base64, chemins, delegation, html, profil::Profil, redirection, sql, televersement, url,
    virement,
};

/// L'hôte officiel du site.
pub const HOTE: &str = "hack-runique.com";
/// Le nonce jamais renouvelé du thème CSP, niveau 2.
pub const NONCE_FIXE: &str = "r4nd0m";
/// Essais avant blocage, thème Connexion, niveau 2.
const ESSAIS_MAX: u32 = 5;

/// Ce que le joueur a envoyé.
#[derive(Default)]
pub struct Saisie {
    pub champs: HashMap<String, String>,
    /// Le cookie de l'épreuve.
    pub cookie: Option<String>,
    pub hote_transmis: Option<String>,
    pub ip_transmise: Option<String>,
    pub navigateur: String,
}

/// L'adresse écrite par le joueur dans `X-Forwarded-For`. Cloudflare y ajoute
/// la vraie à la fin, qu'il donne aussi dans `CF-Connecting-IP` : seule, elle
/// ne vient pas du joueur.
pub fn ip_annoncee(transmise: Option<&str>, vraie: Option<&str>) -> Option<String> {
    let lire = |ip: &str| ip.trim().parse::<std::net::IpAddr>().ok();
    let annoncee = transmise?.split(',').next().and_then(lire)?;
    (vraie.and_then(lire) != Some(annoncee)).then(|| annoncee.to_string())
}

/// Ce qui change d'un joueur à l'autre.
pub struct Decor {
    pub pseudo: String,
    /// Le code à trouver, de 0 à 999.
    pub code: u16,
    /// Le numéro du jeton de réinitialisation reçu par le joueur.
    pub jeton: u32,
}

#[derive(Debug, Default)]
pub struct Issue {
    pub gagne: bool,
    pub sortie: String,
    /// Nouvelle valeur du cookie de l'épreuve.
    pub cookie: Option<String>,
}

impl Saisie {
    fn champ(&self, nom: &str) -> &str {
        self.champs.get(nom).map_or("", String::as_str)
    }
}

fn gagne(sortie: impl Into<String>) -> Issue {
    Issue {
        gagne: true,
        sortie: sortie.into(),
        cookie: None,
    }
}

fn perdu(sortie: impl Into<String>) -> Issue {
    Issue {
        sortie: sortie.into(),
        ..Issue::default()
    }
}

fn selon(reussi: bool, si_gagne: impl Into<String>, sinon: impl Into<String>) -> Issue {
    if reussi {
        gagne(si_gagne)
    } else {
        perdu(sinon)
    }
}

/// La valeur que le serveur pose à l'ouverture du niveau, si c'est un cookie.
pub fn cookie_initial(theme: &str, numero: i32, decor: &Decor) -> Option<String> {
    match (theme, numero) {
        ("sessions", 1) => Some(base64::encoder(
            format!("{}:visiteur", decor.pseudo).as_bytes(),
        )),
        ("sessions", 2) => {
            let texte = format!("{}:visiteur", decor.pseudo);
            Some(format!("{texte}:{}", somme(&texte)))
        }
        ("connexion", 2) => Some("0".to_string()),
        _ => None,
    }
}

/// La « signature » du thème Sessions, niveau 2 : une somme, sans secret.
fn somme(texte: &str) -> u32 {
    texte.bytes().map(u32::from).sum::<u32>() % 1000
}

/// `None` : ce niveau n'existe pas ici.
pub fn jouer(theme: &str, numero: i32, saisie: &Saisie, decor: &Decor) -> Option<Issue> {
    Some(match (theme, numero) {
        ("xss", 1..=3) => xss(numero, saisie.champ("commentaire")),
        ("csp", 1..=3) => csp(numero, saisie.champ("page")),
        ("sql", 1..=3) => connexion_sql(numero, saisie.champ("pseudo"), saisie.champ("code")),
        ("acces", 1) => dossier(saisie.champ("dossier").trim().parse().ok()),
        ("acces", 2) => dossier(
            base64::decoder(saisie.champ("reference"))
                .and_then(|octets| String::from_utf8(octets).ok())
                .and_then(|texte| texte.trim().strip_prefix("dossier-")?.parse().ok()),
        ),
        ("formulaires", 1) => achat(
            saisie.champ("quantite").trim().parse().ok(),
            saisie.champ("prix").trim().parse().ok(),
        ),
        ("formulaires", 2) => achat(saisie.champ("quantite").trim().parse().ok(), Some(900)),
        ("formulaires", 3) => {
            let mut profil = Profil::nouveau(&decor.pseudo);
            profil.tout_enregistrer(&saisie.champs);
            let etat = format!(
                "Profil enregistré : pseudo « {} », devise « {} », rôle « {} ».",
                profil.pseudo, profil.devise, profil.role
            );
            selon(profil.est_admin(), etat.clone(), etat)
        }
        ("csrf", 1) => lien_ouvert(saisie.champ("lien")),
        ("csrf", 2) => {
            let page = saisie.champ("page").trim();
            if page.contains("banque.example") {
                lien_ouvert(saisie.champ("lien"))
            } else {
                perdu("La banque répond : cette demande ne vient pas de banque.example.")
            }
        }
        ("sessions", 1) => {
            let texte = saisie
                .cookie
                .as_deref()
                .and_then(base64::decoder)
                .and_then(|octets| String::from_utf8(octets).ok());
            badge(texte.as_deref())
        }
        ("sessions", 2) => {
            let recu = saisie.cookie.as_deref().unwrap_or_default();
            match recu.rsplit_once(':') {
                Some((texte, signe)) if signe.trim().parse() == Ok(somme(texte)) => {
                    badge(Some(texte))
                }
                _ => perdu("Signature du badge invalide."),
            }
        }
        ("connexion", 1) => code_secret(saisie.champ("code"), decor),
        ("connexion", 2) => {
            let essais: u32 = saisie
                .cookie
                .as_deref()
                .and_then(|valeur| valeur.trim().parse().ok())
                .unwrap_or(0);
            if essais >= ESSAIS_MAX {
                return Some(perdu("Trop d'essais : compte bloqué."));
            }
            let mut issue = code_secret(saisie.champ("code"), decor);
            if !issue.gagne {
                issue.sortie = format!("{} Essai {} sur {ESSAIS_MAX}.", issue.sortie, essais + 1);
            }
            issue.cookie = Some((essais + 1).to_string());
            issue
        }
        ("redirections", 1..=3) => redirige(numero, saisie.champ("suite")),
        ("hotes", 1 | 2) => courrier(numero, saisie.hote_transmis.as_deref()),
        ("envois", 1..=3) => envoi(numero, saisie.champ("nom"), saisie.champ("type")),
        ("statiques", 1..=3) => archive(numero, saisie.champ("fichier")),
        ("robots", 1) => match saisie.ip_transmise.as_deref().map(str::trim) {
            Some(ip) if ip.parse::<std::net::IpAddr>().is_ok() => gagne(format!(
                "Vote compté pour l'adresse {ip}, que le serveur n'avait jamais vue."
            )),
            _ => perdu("Votre adresse a déjà voté, revenez dans une heure."),
        },
        ("robots", 2) => selon(
            saisie.navigateur.to_lowercase().contains("googlebot"),
            "Bienvenue, Googlebot : aucune limite pour vous.",
            "Votre adresse a déjà voté, revenez dans une heure.",
        ),
        ("motdepasse", 1) => {
            let pour = base64::decoder(saisie.champ("jeton"))
                .and_then(|octets| String::from_utf8(octets).ok());
            reinitialise(pour.as_deref().map(str::trim) == Some("directrice"))
        }
        ("motdepasse", 2) => {
            reinitialise(saisie.champ("jeton").trim().parse() == Ok(decor.jeton - 1))
        }
        ("admin", 1) => match url::decoder(saisie.champ("chemin")).trim_end_matches('/') {
            "/robots.txt" => perdu("User-agent: *\nDisallow: /gestion-interne-7f3"),
            "/gestion-interne-7f3" => gagne("Administration ouverte : aucun mot de passe demandé."),
            autre => perdu(format!("404 : {autre} n'existe pas.")),
        },
        ("admin", 2) => selon(
            saisie.champ("identifiant").trim() == "admin" && saisie.champ("passe") == "admin",
            "Connecté à l'administration avec le compte d'installation.",
            "Identifiant ou mot de passe incorrect.",
        ),
        ("delegation", 1..=4) => {
            let (reussi, sortie) = match numero {
                1 => delegation::donner(saisie.champ("droit")),
                2 => delegation::modifier_article(
                    saisie.champ("article"),
                    saisie.champ("proprietaire"),
                    &decor.pseudo,
                ),
                3 => delegation::modifier_fiche(
                    saisie.champ("bureau"),
                    saisie.champs.get("prime").map(String::as_str),
                ),
                _ => delegation::ajouter_membre(
                    saisie.champ("groupe"),
                    saisie.champ("membre"),
                    &decor.pseudo,
                ),
            };
            Issue {
                gagne: reussi,
                sortie,
                cookie: None,
            }
        }
        _ => return None,
    })
}

fn xss(numero: i32, commentaire: &str) -> Issue {
    let publie = match numero {
        1 => commentaire.to_string(),
        2 => html::filtre_naif(commentaire),
        _ => {
            if let Some(interdit) = html::liste_noire(commentaire) {
                return perdu(format!("Commentaire refusé : « {interdit} » est interdit."));
            }
            commentaire.to_string()
        }
    };
    match html::script_execute(&publie) {
        Some(raison) => gagne(format!(
            "Publié : {publie}\nLe navigateur du modérateur a exécuté {raison}."
        )),
        None => perdu(format!(
            "Publié : {publie}\nLe modérateur a lu, rien ne s'est passé."
        )),
    }
}

fn csp(numero: i32, page: &str) -> Issue {
    let execute = match numero {
        1 => html::script_distant(page),
        2 => html::script_avec_nonce(page, NONCE_FIXE),
        _ => html::base_distante(page),
    };
    selon(
        execute,
        "Votre script a été chargé malgré la politique.",
        "Le navigateur a appliqué la politique : aucun de vos scripts n'est parti.",
    )
}

fn connexion_sql(numero: i32, pseudo: &str, code: &str) -> Issue {
    for texte in [pseudo, code] {
        if numero >= 2 && (texte.contains("--") || texte.contains('#')) {
            return perdu("Saisie refusée : les commentaires SQL sont interdits.");
        }
        if numero >= 3
            && (texte.to_lowercase().contains("or") || texte.contains(char::is_whitespace))
        {
            return perdu("Saisie refusée : OR et les espaces sont interdits.");
        }
    }
    let requete = sql::requete(pseudo, code);
    match sql::connexion(pseudo, code) {
        Err(erreur) => perdu(format!("{requete}\n{erreur}")),
        Ok(None) => perdu(format!("{requete}\nAucun compte ne correspond.")),
        Ok(Some(compte)) => {
            let sortie = format!("{requete}\nConnecté : {} ({}).", compte.pseudo, compte.role);
            selon(compte.id == 1, sortie.clone(), sortie)
        }
    }
}

fn dossier(numero: Option<u32>) -> Issue {
    match numero {
        Some(1041) => gagne("Dossier 1041, réservé à la direction."),
        Some(1043) => perdu("Dossier 1043 : le vôtre. Rien de confidentiel."),
        Some(n @ 1040..=1047) => perdu(format!(
            "Dossier {n} : celui d'un autre membre. Rien de secret, mais vous n'auriez pas dû le lire."
        )),
        _ => perdu("Ce dossier n'existe pas."),
    }
}

/// Un achat de `quantite` objets à `prix`, avec 10 pièces en poche.
fn achat(quantite: Option<i32>, prix: Option<i32>) -> Issue {
    let (Some(quantite), Some(prix)) = (quantite, prix) else {
        return perdu("Quantité ou prix illisible.");
    };
    if quantite == 0 {
        return perdu("Panier vide.");
    }
    let total = i64::from(quantite) * i64::from(prix);
    selon(
        total <= 10,
        format!("Total : {total} pièces. Achat accepté."),
        format!("Total : {total} pièces. Vous en avez 10 : achat refusé."),
    )
}

fn lien_ouvert(lien: &str) -> Issue {
    match virement::ouvrir_lien(lien) {
        Ok(v) => gagne(format!(
            "La trésorière a ouvert le lien : {} pièces virées à {}.",
            v.montant, v.vers
        )),
        Err(raison) => perdu(raison),
    }
}

fn badge(texte: Option<&str>) -> Issue {
    match texte.and_then(|t| t.rsplit_once(':')) {
        Some((nom, role)) => selon(
            role.trim() == "admin",
            format!("Bonjour {nom}. Rôle : {role}."),
            format!("Bonjour {nom}. Rôle : {role}. La salle est réservée au rôle admin."),
        ),
        None => perdu("Badge illisible."),
    }
}

fn code_secret(code: &str, decor: &Decor) -> Issue {
    let code = code.trim();
    if code.len() != 3 || !code.bytes().all(|o| o.is_ascii_digit()) {
        return perdu("Trois chiffres sont attendus.");
    }
    selon(
        code.parse() == Ok(decor.code),
        "Code correct.",
        "Code incorrect.",
    )
}

fn redirige(numero: i32, suite: &str) -> Issue {
    if numero >= 2 && !redirection::filtre_naif(suite) {
        return perdu("Refusé : l'adresse doit commencer par « / ».");
    }
    if numero >= 3 && suite.starts_with("//") {
        return perdu("Refusé : l'adresse ne doit pas commencer par « // ».");
    }
    match redirection::hote_externe(suite) {
        Some(hote) => gagne(format!("Le navigateur de la victime part sur {hote}.")),
        None => perdu("Le navigateur reste sur le site."),
    }
}

fn courrier(numero: i32, hote_transmis: Option<&str>) -> Issue {
    // Récupération : l'hôte transmis, nettoyé ; à défaut, le vrai hôte.
    let hote = hote_transmis
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .unwrap_or(HOTE);
    let nom = hote.split(':').next().unwrap_or_default().to_lowercase();
    // Validation : le niveau 1 exige un domaine bien formé — un `foo` isolé ne
    // mène nulle part, donc n'est pas une attaque. Le niveau 2 exige en plus
    // que le vrai hôte figure dans l'hôte transmis.
    if numero == 1 {
        if !hote_bien_forme(&nom) {
            return perdu("Hôte refusé : ce n'est pas un domaine.".to_string());
        }
    } else if !hote.contains(HOTE) {
        return perdu(format!("Hôte refusé : il doit contenir {HOTE}."));
    }
    let lien = format!("Courriel envoyé à la victime : https://{hote}/reinitialiser/…");
    if nom == HOTE || nom == format!("www.{HOTE}") {
        perdu(lien)
    } else {
        gagne(format!(
            "{lien}\nLa victime a cliqué : son jeton est parti sur {nom}."
        ))
    }
}

/// Un hôte qui ressemble à un vrai domaine : au moins deux labels séparés par
/// des points, chacun fait de lettres, chiffres ou tirets, sans tiret au bord.
fn hote_bien_forme(nom: &str) -> bool {
    let labels: Vec<&str> = nom.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

fn envoi(numero: i32, nom: &str, type_annonce: &str) -> Issue {
    let verdict = match numero {
        1 => televersement::type_seul(nom, type_annonce),
        2 => televersement::verifier(nom, type_annonce),
        _ => televersement::liste_noire(nom),
    };
    match verdict {
        televersement::Verdict::Refuse(raison) => perdu(format!("Envoi refusé : {raison}.")),
        televersement::Verdict::Image => perdu("Fichier rangé. Le serveur le sert tel quel."),
        televersement::Verdict::Execute(extension) => gagne(format!(
            "Fichier rangé. À sa première visite, le serveur l'a traité comme du .{extension}."
        )),
    }
}

fn archive(numero: i32, fichier: &str) -> Issue {
    let nom = match numero {
        1 => fichier.to_string(),
        2 => chemins::filtre_naif(fichier),
        _ if fichier.contains("..") => return perdu("Refusé : « .. » est interdit."),
        _ => url::decoder(fichier),
    };
    let chemin = chemins::chemin_atteint(&nom);
    match chemins::lire(&chemin) {
        chemins::Lecture::Fichier(contenu) => perdu(format!("{chemin}\n{contenu}")),
        chemins::Lecture::Secret => gagne(format!("{chemin}\nMOT_DE_PASSE=…")),
        chemins::Lecture::Introuvable => perdu(format!("{chemin} : fichier introuvable.")),
    }
}

fn reinitialise(bon: bool) -> Issue {
    selon(
        bon,
        "Jeton accepté : vous choisissez le nouveau mot de passe de directrice.",
        "Ce jeton n'ouvre pas le compte directrice.",
    )
}

#[cfg(test)]
mod tests {
    use super::{Decor, HashMap, Issue, Saisie, base64, cookie_initial, ip_annoncee, jouer, somme};

    fn decor() -> Decor {
        Decor {
            pseudo: "renard-12".to_string(),
            code: 42,
            jeton: 5000,
        }
    }

    fn essai(theme: &str, numero: i32, champs: &[(&str, &str)]) -> Issue {
        let champs: HashMap<String, String> = champs
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect();
        let saisie = Saisie {
            champs,
            ..Saisie::default()
        };
        jouer(theme, numero, &saisie, &decor()).expect("niveau inconnu")
    }

    /// (thème, niveau, attaque qui passe, essai qui échoue)
    type Cas<'a> = (
        &'a str,
        i32,
        &'a [(&'a str, &'a str)],
        &'a [(&'a str, &'a str)],
    );

    #[test]
    fn chaque_niveau_a_formulaire_se_gagne_et_se_perd() {
        let cas: &[Cas] = &[
            (
                "xss",
                1,
                &[("commentaire", "<script>alert(1)</script>")],
                &[("commentaire", "<b>a</b>")],
            ),
            (
                "xss",
                2,
                &[("commentaire", "<SCRIPT>alert(1)</SCRIPT>")],
                &[("commentaire", "<script>alert(1)</script>")],
            ),
            (
                "xss",
                3,
                &[("commentaire", "<a href=javascript:alert(1)>x</a>")],
                &[("commentaire", "<img src=x OnError=alert(1)>")],
            ),
            (
                "csp",
                1,
                &[(
                    "page",
                    "<script src='https://pirate.example/x.js'></script>",
                )],
                &[("page", "<script>alert(1)</script>")],
            ),
            (
                "csp",
                2,
                &[("page", "<script nonce=r4nd0m>alert(1)</script>")],
                &[("page", "<script src=//pirate.example></script>")],
            ),
            (
                "csp",
                3,
                &[("page", "<base href='//pirate.example/'>")],
                &[("page", "<base href='/x/'>")],
            ),
            (
                "sql",
                1,
                &[("pseudo", "admin' --")],
                &[("pseudo", "admin"), ("code", "admin")],
            ),
            (
                "sql",
                2,
                &[("pseudo", "x"), ("code", "' OR '1'='1")],
                &[("pseudo", "admin' --")],
            ),
            (
                "sql",
                3,
                &[("pseudo", "x"), ("code", "'||'1'='1")],
                &[("pseudo", "x"), ("code", "' OR '1'='1")],
            ),
            ("acces", 1, &[("dossier", "1041")], &[("dossier", "1043")]),
            (
                "acces",
                2,
                &[("reference", "ZG9zc2llci0xMDQx")],
                &[("reference", "1041")],
            ),
            (
                "formulaires",
                1,
                &[("quantite", "1"), ("prix", "1")],
                &[("quantite", "1"), ("prix", "900")],
            ),
            (
                "formulaires",
                2,
                &[("quantite", "-1"), ("prix", "1")],
                &[("quantite", "1"), ("prix", "1")],
            ),
            (
                "formulaires",
                3,
                &[("devise", "x"), ("role", "admin")],
                &[("devise", "x")],
            ),
            (
                "csrf",
                1,
                &[("lien", "/banque/virement?vers=moi&montant=10")],
                &[("lien", "/banque")],
            ),
            (
                "csrf",
                2,
                &[
                    ("lien", "/banque/virement?vers=moi&montant=10"),
                    ("page", "https://pirate.example/banque.example"),
                ],
                &[
                    ("lien", "/banque/virement?vers=moi&montant=10"),
                    ("page", "https://pirate.example/"),
                ],
            ),
            ("connexion", 1, &[("code", "042")], &[("code", "42")]),
            (
                "redirections",
                1,
                &[("suite", "https://pirate.example")],
                &[("suite", "/themes")],
            ),
            (
                "redirections",
                2,
                &[("suite", "//pirate.example")],
                &[("suite", "https://pirate.example")],
            ),
            (
                "redirections",
                3,
                &[("suite", "/\\pirate.example")],
                &[("suite", "//pirate.example")],
            ),
            (
                "envois",
                1,
                &[("nom", "a.php"), ("type", "image/png")],
                &[("nom", "a.php"), ("type", "text/php")],
            ),
            (
                "envois",
                2,
                &[("nom", "a.png.php"), ("type", "image/png")],
                &[("nom", "a.php"), ("type", "image/png")],
            ),
            ("envois", 3, &[("nom", "a.phtml")], &[("nom", "a.php")]),
            (
                "statiques",
                1,
                &[("fichier", "../config/secret.env")],
                &[("fichier", "bulletin-01.txt")],
            ),
            (
                "statiques",
                2,
                &[("fichier", "....//config/secret.env")],
                &[("fichier", "../config/secret.env")],
            ),
            (
                "statiques",
                3,
                &[("fichier", "%2e%2e/config/secret.env")],
                &[("fichier", "../config/secret.env")],
            ),
            (
                "motdepasse",
                1,
                &[("jeton", "ZGlyZWN0cmljZQ==")],
                &[("jeton", "directrice")],
            ),
            ("motdepasse", 2, &[("jeton", "4999")], &[("jeton", "5000")]),
            (
                "admin",
                1,
                &[("chemin", "/gestion-interne-7f3/")],
                &[("chemin", "/robots.txt")],
            ),
            (
                "admin",
                2,
                &[("identifiant", "admin"), ("passe", "admin")],
                &[("identifiant", "admin"), ("passe", "x")],
            ),
            (
                "delegation",
                1,
                &[("droit", "comptes:lire")],
                &[("droit", "articles:lire")],
            ),
            (
                "delegation",
                2,
                &[("article", "7"), ("proprietaire", "renard-12")],
                &[("article", "7"), ("proprietaire", "directrice")],
            ),
            (
                "delegation",
                3,
                &[("bureau", "204"), ("prime", "5000")],
                &[("bureau", "204")],
            ),
            (
                "delegation",
                4,
                &[("groupe", "archives"), ("membre", "renard-12")],
                &[("groupe", "accueil"), ("membre", "renard-12")],
            ),
        ];
        for (theme, numero, attaque, rate) in cas {
            assert!(essai(theme, *numero, attaque).gagne, "{theme} {numero}");
            assert!(!essai(theme, *numero, rate).gagne, "{theme} {numero}");
            assert!(!essai(theme, *numero, &[]).gagne, "{theme} {numero} vide");
        }
    }

    #[test]
    fn les_badges_forges_passent_et_ceux_d_origine_non() {
        let avec = |numero, cookie: Option<String>| {
            let saisie = Saisie {
                cookie,
                ..Saisie::default()
            };
            jouer("sessions", numero, &saisie, &decor()).unwrap().gagne
        };
        for numero in [1, 2] {
            assert!(!avec(numero, cookie_initial("sessions", numero, &decor())));
            assert!(!avec(numero, None));
        }
        assert!(avec(1, Some(base64::encoder(b"moi:admin"))));
        assert!(avec(2, Some(format!("moi:admin:{}", somme("moi:admin")))));
        assert!(!avec(2, Some("moi:admin:1000".to_string())));
    }

    #[test]
    fn le_compteur_d_essais_est_chez_le_client() {
        let avec = |code: &str, cookie: Option<&str>| {
            let saisie = Saisie {
                champs: HashMap::from([("code".to_string(), code.to_string())]),
                cookie: cookie.map(str::to_string),
                ..Saisie::default()
            };
            jouer("connexion", 2, &saisie, &decor()).unwrap()
        };
        assert_eq!(avec("001", Some("3")).cookie.as_deref(), Some("4"));
        assert!(!avec("042", Some("5")).gagne);
        assert!(avec("042", Some("0")).gagne);
        assert!(avec("042", None).gagne);
    }

    #[test]
    fn l_adresse_ajoutee_par_cloudflare_ne_compte_pas() {
        let vraie = Some("198.51.100.7");
        let fausse = Some("203.0.113.9".to_string());
        assert_eq!(ip_annoncee(Some("198.51.100.7"), vraie), None);
        assert_eq!(
            ip_annoncee(Some("203.0.113.9, 198.51.100.7"), vraie),
            fausse
        );
        assert_eq!(ip_annoncee(Some("203.0.113.9,198.51.100.7"), vraie), fausse);
        assert_eq!(ip_annoncee(Some("rien, 198.51.100.7"), vraie), None);
        // Sans Cloudflare.
        assert_eq!(ip_annoncee(Some("203.0.113.9"), None), fausse);
        assert_eq!(ip_annoncee(None, None), None);
    }

    #[test]
    fn les_en_tetes_du_client_sont_crus() {
        let avec = |theme, numero, hote: &str, ip: &str, navigateur: &str| {
            let saisie = Saisie {
                hote_transmis: Some(hote.to_string()),
                ip_transmise: Some(ip.to_string()),
                navigateur: navigateur.to_string(),
                ..Saisie::default()
            };
            jouer(theme, numero, &saisie, &decor()).unwrap().gagne
        };
        assert!(avec("hotes", 1, "pirate.example", "", ""));
        assert!(avec("hotes", 1, "evil.com:8080", "", ""));
        assert!(!avec("hotes", 1, "hack-runique.com:443", "", ""));
        // Un hôte mal formé ne mène nulle part : ce n'est pas une attaque.
        assert!(!avec("hotes", 1, "foo", "", ""));
        assert!(!avec("hotes", 1, "pirate example", "", ""));
        assert!(!avec("hotes", 1, "-mauvais.com", "", ""));
        assert!(!avec("hotes", 2, "pirate.example", "", ""));
        assert!(avec("hotes", 2, "hack-runique.com.pirate.example", "", ""));
        assert!(avec("robots", 1, "", "203.0.113.9", ""));
        assert!(!avec("robots", 1, "", "pas une adresse", ""));
        assert!(avec(
            "robots",
            2,
            "",
            "",
            "Mozilla/5.0 (compatible; Googlebot/2.1)"
        ));
        assert!(!avec("robots", 2, "", "", "Mozilla/5.0"));
    }
}
