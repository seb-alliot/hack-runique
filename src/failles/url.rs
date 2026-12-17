//! Lecture d'une URL comme un serveur la lit : chemin, paramètres, `%xx`.

/// `%41` devient `A`, `+` une espace. Une séquence incomplète reste telle quelle.
pub fn decoder(texte: &str) -> String {
    let octets = texte.as_bytes();
    let mut sortie = Vec::with_capacity(octets.len());
    let mut i = 0;
    while i < octets.len() {
        let hexa = |j: usize| {
            octets
                .get(j)
                .and_then(|o| char::from(*o).to_digit(16))
                .map(|v| v as u8)
        };
        match octets[i] {
            b'%' => match (hexa(i + 1), hexa(i + 2)) {
                (Some(haut), Some(bas)) => {
                    sortie.push(haut * 16 + bas);
                    i += 2;
                }
                _ => sortie.push(b'%'),
            },
            b'+' => sortie.push(b' '),
            autre => sortie.push(autre),
        }
        i += 1;
    }
    String::from_utf8_lossy(&sortie).into_owned()
}

/// Le chemin et les paramètres d'une adresse, complète ou relative au site.
pub fn chemin_et_parametres(adresse: &str) -> (String, Vec<(String, String)>) {
    let adresse = adresse.trim();
    let sans_hote = match adresse.split_once("://") {
        Some((_, reste)) => reste.find('/').map_or("/", |debut| &reste[debut..]),
        None => adresse,
    };
    let sans_ancre = sans_hote.split('#').next().unwrap_or_default();
    let (chemin, requete) = sans_ancre.split_once('?').unwrap_or((sans_ancre, ""));
    let parametres = requete
        .split('&')
        .filter(|paire| !paire.is_empty())
        .map(|paire| {
            let (nom, valeur) = paire.split_once('=').unwrap_or((paire, ""));
            (decoder(nom), decoder(valeur))
        })
        .collect();
    (decoder(chemin), parametres)
}

#[cfg(test)]
mod tests {
    use super::{chemin_et_parametres, decoder};

    #[test]
    fn le_decodage_garde_ce_qu_il_ne_comprend_pas() {
        assert_eq!(decoder("l%C3%A9a+b"), "léa b");
        assert_eq!(decoder("100%"), "100%");
        assert_eq!(decoder("%zz%4"), "%zz%4");
    }

    #[test]
    fn une_adresse_complete_ou_relative() {
        let attendu = (
            "/banque/virement".to_string(),
            vec![("vers".to_string(), "moi".to_string())],
        );
        for adresse in [
            "/banque/virement?vers=moi",
            "https://banque.example/banque/virement?vers=moi#fin",
        ] {
            assert_eq!(chemin_et_parametres(adresse), attendu);
        }
        assert_eq!(chemin_et_parametres("https://site").0, "/");
    }
}
