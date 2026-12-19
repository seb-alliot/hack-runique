//! Les flags et les secrets des joueurs. Rien n'est enregistré : tout se
//! recalcule à partir de `HACK_FLAG_KEY`.
use std::{fmt::Display, sync::OnceLock};

use runique::{
    hmac::KeyInit,
    prelude::{Hmac, Mac, Pk, Sha256},
};

static CLE: OnceLock<String> = OnceLock::new();

/// À appeler au démarrage, une fois le `.env` lu.
pub fn charger_cle() -> Result<(), String> {
    let cle = std::env::var("HACK_FLAG_KEY").unwrap_or_default();
    if cle.len() < 32 {
        return Err("HACK_FLAG_KEY manque dans le .env, ou fait moins de 32 caractères".into());
    }
    CLE.set(cle).map_err(|_| "clé déjà chargée".into())
}

fn empreinte(usage: &str, pour: impl Display) -> [u8; 32] {
    let cle = CLE.get().expect("charger_cle est appelée au démarrage");
    let mut mac =
        Hmac::<Sha256>::new_from_slice(cle.as_bytes()).expect("HMAC accepte toute longueur de clé");
    mac.update(format!("{usage}\n{pour}").as_bytes());
    mac.finalize().into_bytes().into()
}

fn hexa(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

/// Le flag d'un joueur pour un niveau.
pub fn flag(joueur: Pk, theme: &str, numero: i32) -> String {
    let e = empreinte("flag", format!("{joueur}\n{theme}\n{numero}"));
    format!("HACK{{{}}}", hexa(&e[..10]))
}

/// Le flag rangé dans un vrai secret du site, le même pour tous.
pub fn flag_commun(theme: &str) -> String {
    format!("RUNIQUE{{{}}}", hexa(&empreinte("commun", theme)[..10]))
}

pub fn est_bon(saisi: &str, joueur: Pk, theme: &str, numero: i32, runique: bool) -> bool {
    let saisi = saisi.trim();
    saisi == flag(joueur, theme, numero) || (runique && saisi == flag_commun(theme))
}

/// Un nombre stable de 0 à `sous` - 1.
pub fn nombre(usage: &str, joueur: Pk, sous: u32) -> u32 {
    let e = empreinte(usage, joueur);
    u32::from_be_bytes([e[0], e[1], e[2], e[3]]) % sous
}

/// Le mot de passe du dernier niveau « Mots de passe ».
pub fn passe_a_casser() -> String {
    hexa(&empreinte("passe", "")[..8])
}
