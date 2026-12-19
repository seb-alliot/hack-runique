use runique::prelude::*;

mod admin;
mod bac;
mod catalogue;
mod drapeaux;
mod entities;
mod failles;
mod forms;
mod progression;
mod sauvegarde;
mod technos;
mod url;
mod views;

use runique::app::builder::RuniqueAppBuilder as builder;

/// L'adresse publique, dont partent tous les liens envoyés par courriel.
pub const ADRESSE: &str = "https://hack-runique.com";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `lancer.sh` écrit cette sortie dans `bac.env` : rien d'autre ne s'affiche.
    if std::env::args().nth(1).as_deref() == Some("bac-env") {
        drapeaux::charger_cle()?;
        print!("{}", bac::reglages());
        return Ok(());
    }

    password_init(PasswordConfig::auto_with(Manual::Argon2));
    let config = RuniqueConfig::from_env();
    if bac::demande() {
        return bac::lancer(config).await;
    }
    drapeaux::charger_cle()?;

    let db = DatabaseConfig::from_env()?.build().connect().await?;
    progression::preparer(&db).await?;
    cacher_le_fichier_prive()?;
    views::runique_reel::demarrer_nettoyage();
    views::compte::demarrer_nettoyage(db.clone());
    sauvegarde::demarrer(db.clone());

    builder::new(config)
        .routes(url::routes())
        .with_lang("fr")
        .with_public_url(ADRESSE)
        .with_database(db)
        .with_password_reset(|pr| {
            pr.forgot_template("auth/oubli.html")
                .reset_template("auth/reinitialiser.html")
        })
        .statics()
        .middleware(|m| {
            m.with_session_memory_limit(32 * 1024 * 1024, 64 * 1024 * 1024)
                .with_anti_bot()
                .with_allowed_hosts(|h| {
                    h.host("hack-runique.com")
                        .host("www.hack-runique.com")
                        .host("127.0.0.1:3100")
                        .host("localhost:3100")
                })
                .with_csp(|c| c.policy(SecurityPolicy::strict()))
        })
        .with_admin(admin::config)
        .build()
        .await
        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?
        .run()
        .await?;
    Ok(())
}

/// La cible du thème Fichiers servis, à côté du dossier `static`.
fn cacher_le_fichier_prive() -> std::io::Result<()> {
    std::fs::create_dir_all("prive")?;
    std::fs::write(
        "prive/flag.txt",
        format!("{}\n", drapeaux::flag_commun("statiques")),
    )
}
