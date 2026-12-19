//! Une copie de la base par jour, gardée sept jours, dans le dossier
//! `HACK_SAUVEGARDES`. Sans cette variable, aucune copie.
use std::{
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use runique::prelude::{DatabaseConnection, Utc, tokio, tracing};
use sea_orm::ConnectionTrait;

const GARDEES: usize = 7;
const HEURE: std::time::Duration = std::time::Duration::from_secs(3_600);

pub fn demarrer(db: DatabaseConnection) {
    let Some(dossier) = std::env::var_os("HACK_SAUVEGARDES").map(PathBuf::from) else {
        return;
    };
    tokio::spawn(async move {
        let mut passage = tokio::time::interval(HEURE);
        loop {
            passage.tick().await;
            match copier(&db, &dossier).await {
                Ok(true) => tracing::info!("base sauvegardée"),
                Ok(false) => {}
                Err(e) => tracing::error!(erreur = %e, "base non sauvegardée"),
            }
        }
    });
}

/// `false` : la copie du jour existe déjà.
async fn copier(
    db: &DatabaseConnection,
    dossier: &Path,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let copie = dossier.join(format!("hack-{}.db", Utc::now().format("%Y-%m-%d")));
    if copie.exists() {
        return Ok(false);
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dossier)?;
    // Sous un autre nom d'abord : une copie interrompue ne compte pas.
    let en_cours = dossier.join("en-cours.tmp");
    if en_cours.exists() {
        fs::remove_file(&en_cours)?;
    }
    let cible = en_cours.to_string_lossy().replace('\'', "''");
    db.execute_unprepared(&format!("VACUUM INTO '{cible}'"))
        .await?;
    fs::rename(&en_cours, &copie)?;
    effacer_anciennes(dossier)?;
    Ok(true)
}

fn effacer_anciennes(dossier: &Path) -> io::Result<()> {
    let mut copies = Vec::new();
    for fichier in fs::read_dir(dossier)? {
        let fichier = fichier?;
        let nom = fichier.file_name().to_string_lossy().into_owned();
        if nom.starts_with("hack-") && nom.ends_with(".db") {
            copies.push(fichier.path());
        }
    }
    // La date est dans le nom : l'ordre alphabétique est celui des jours.
    copies.sort();
    let de_trop = copies.len().saturating_sub(GARDEES);
    for ancienne in &copies[..de_trop] {
        fs::remove_file(ancienne)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::effacer_anciennes;

    #[test]
    fn sept_copies_restent_les_plus_recentes() {
        let dossier = std::env::temp_dir().join(format!("hack-copies-{}", std::process::id()));
        fs::create_dir_all(&dossier).unwrap();
        for jour in 1..=9 {
            fs::write(dossier.join(format!("hack-2026-12-{jour:02}.db")), "").unwrap();
        }
        fs::write(dossier.join("autre.txt"), "").unwrap();

        effacer_anciennes(&dossier).unwrap();

        let mut noms: Vec<String> = fs::read_dir(&dossier)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        noms.sort();
        fs::remove_dir_all(&dossier).unwrap();
        assert_eq!(noms.len(), 8);
        assert_eq!(noms[0], "autre.txt");
        assert_eq!(noms[1], "hack-2026-12-03.db");
    }
}
