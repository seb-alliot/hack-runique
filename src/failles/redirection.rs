//! Thème Redirections : où mène vraiment une adresse.

/// Le défaut de l'épreuve : « commence par `/` » n'est pas « reste sur le site ».
pub fn filtre_naif(suite: &str) -> bool {
    suite.starts_with('/')
}

/// L'hôte où un navigateur irait, ou `None` s'il reste sur le site.
pub fn hote_externe(suite: &str) -> Option<String> {
    // Ce que fait un navigateur : espaces de tête, tabulations et retours à la
    // ligne retirés, `\` lu comme `/`.
    let adresse: String = suite
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_control())
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .map(|c| if c == '\\' { '/' } else { c })
        .collect();
    let minuscules = adresse.to_ascii_lowercase();
    let reste = ["https:", "http:"]
        .iter()
        .find_map(|schema| minuscules.strip_prefix(schema))
        .or_else(|| minuscules.starts_with("//").then_some(minuscules.as_str()))?;
    let autorite = reste
        .trim_start_matches('/')
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let hote = autorite.rsplit('@').next().unwrap_or_default();
    let hote = hote.split(':').next().unwrap_or_default();
    (!hote.is_empty()).then(|| hote.to_string())
}

#[cfg(test)]
mod tests {
    use super::{filtre_naif, hote_externe};

    #[test]
    fn le_filtre_laisse_sortir_une_adresse_sans_schema() {
        for suite in [
            "//pirate.example",
            "/\\pirate.example/x",
            "/\t/pirate.example?a=1",
            "//moi@pirate.example:8080/",
            "///pirate.example",
        ] {
            assert!(filtre_naif(suite), "{suite:?}");
            assert_eq!(hote_externe(suite).as_deref(), Some("pirate.example"));
        }
        assert!(!filtre_naif("https://pirate.example"));
    }

    #[test]
    fn un_chemin_du_site_reste_sur_le_site() {
        for suite in [
            "/",
            "/epreuves",
            "/a//b",
            "/?u=https://x.example",
            "//",
            "epreuves",
        ] {
            assert_eq!(hote_externe(suite), None, "{suite:?}");
        }
    }
}
