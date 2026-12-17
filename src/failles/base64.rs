//! Base64, pour les thèmes Accès, Sessions et Mots de passe.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 « URL » sans `=` : tous les caractères passent dans un cookie.
pub fn encoder(octets: &[u8]) -> String {
    let mut sortie = String::with_capacity(octets.len().div_ceil(3) * 4);
    for bloc in octets.chunks(3) {
        let groupe = (u32::from(bloc[0]) << 16)
            | (u32::from(bloc.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(bloc.get(2).copied().unwrap_or(0));
        for rang in 0..=bloc.len() {
            let indice = (groupe >> (18 - 6 * rang)) & 63;
            sortie.push(char::from(ALPHABET[indice as usize]));
        }
    }
    sortie
}

/// Accepte les deux alphabets, avec ou sans `=` : le joueur se sert de l'outil
/// qu'il veut.
pub fn decoder(texte: &str) -> Option<Vec<u8>> {
    let mut sortie = Vec::with_capacity(texte.len() / 4 * 3);
    let (mut reserve, mut bits) = (0_u32, 0_u32);
    for caractere in texte.trim().trim_end_matches('=').bytes() {
        let valeur = match caractere {
            b'A'..=b'Z' => caractere - b'A',
            b'a'..=b'z' => caractere - b'a' + 26,
            b'0'..=b'9' => caractere - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        reserve = ((reserve << 6) | u32::from(valeur)) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            sortie.push(((reserve >> bits) & 0xFF) as u8);
        }
    }
    Some(sortie)
}

#[cfg(test)]
mod tests {
    use super::{decoder, encoder};

    #[test]
    fn aller_et_retour() {
        for texte in ["", "a", "ab", "abc", "{\"role\":\"visiteur\"}", "éà€"] {
            assert_eq!(
                decoder(&encoder(texte.as_bytes())).as_deref(),
                Some(texte.as_bytes())
            );
        }
    }

    #[test]
    fn valeurs_connues() {
        assert_eq!(encoder(b"foobar"), "Zm9vYmFy");
        assert_eq!(encoder(b"fooba"), "Zm9vYmE");
        assert_eq!(decoder("Zm9vYg==").as_deref(), Some(&b"foob"[..]));
        assert_eq!(decoder("+/8=").as_deref(), Some(&[0xFB, 0xFF][..]));
        assert_eq!(decoder("pas du base64 !"), None);
    }
}
