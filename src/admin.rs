//! L'administration du site. Les joueurs attaquent celle du bac à sable.
use runique::{
    admin::{AdminSite, ModelAdmin},
    app::staging::AdminStaging,
    auth::LoginGuard,
    middleware::rate_limit::RateLimiter,
};
use sea_orm::Order;

use crate::entities::{coffre, joueur, niveau, partie, signalement, tentative};

pub fn config(admin: AdminStaging) -> AdminStaging {
    admin
        .site_title("hack-runique")
        .path("/administration/")
        // Devant le chemin, pour que l'adresse ne se devine pas.
        .prefix("/gestion-cd1fdaac4b1d")
        .view_site_url("/")
        .with_rate_limiter(RateLimiter::new().max_requests(20).retry_after(600))
        .with_login_guard(LoginGuard::new().max_attempts(5).lockout_secs(600))
        .page_size(25)
        .resource_order([
            "signalement",
            "tentative",
            "partie",
            "joueur",
            "niveau",
            "coffre",
        ])
        .site(site)
}

fn signalements() -> ModelAdmin<signalement::Entity> {
    use signalement::Column::*;
    ModelAdmin::new().title("Failles signalées").list(|l| {
        l.display([CreeLe, Techno, JoueurId, Recit])
            .sortable([CreeLe, Techno])
            .ordering([(CreeLe, Order::Desc)])
            .search([Techno, Recit])
            .filter([Techno])
            .empty_value("—")
    })
}

fn tentatives() -> ModelAdmin<tentative::Entity> {
    use tentative::Column::*;
    ModelAdmin::new()
        .title("Attaques contre Runique")
        .list(|l| {
            l.display([CreeLe, Suite, NiveauId, JoueurId, Saisie])
                .sortable([CreeLe])
                .ordering([(CreeLe, Order::Desc)])
                .search([Saisie])
                .filter([Suite, NiveauId])
        })
}

fn parties() -> ModelAdmin<partie::Entity> {
    use partie::Column::*;
    ModelAdmin::new()
        .title("Parties et attaques réussies")
        .list(|l| {
            l.display([NiveauId, JoueurId, Essais, Duree, ReussieLe, Attaque])
                .sortable([Essais, Duree, ReussieLe])
                .ordering([(CommenceeLe, Order::Desc)])
                .search([Attaque])
                .filter([NiveauId])
                .empty_value("—")
        })
}

fn joueurs() -> ModelAdmin<joueur::Entity> {
    use joueur::Column::*;
    ModelAdmin::new().title("Joueurs").list(|l| {
        l.display([Pseudo, AuClassement, Chrono, CreeLe])
            .sortable([Pseudo, CreeLe])
            .ordering([(CreeLe, Order::Desc)])
            .search([Pseudo])
            .action(AuClassement, false, "Retirer du classement")
            .action(AuClassement, true, "Remettre au classement")
    })
}

fn niveaux() -> ModelAdmin<niveau::Entity> {
    use niveau::Column::*;
    ModelAdmin::new()
        .title("Niveaux")
        .list(|l| {
            l.display([Theme, Numero, Titre, Points, Runique, Ouvert])
                .sortable([Theme, Numero])
                .ordering([(Theme, Order::Asc), (Numero, Order::Asc)])
                .search([Titre, Enonce])
                .filter([Theme])
                .action(Ouvert, true, "Ouvrir")
                .action(Ouvert, false, "Fermer")
        })
        // Le thème et le numéro désignent le moteur : fixés à la création.
        .form(|f| {
            f.fields([
                Theme, Numero, Titre, Enonce, Indice, Points, Runique, Ouvert,
            ])
            .create_only([Theme, Numero])
        })
}

pub fn coffres() -> ModelAdmin<coffre::Entity> {
    use coffre::Column::*;
    ModelAdmin::new()
        .title("Coffres")
        .list(|l| l.display([Nom, Ouvert]).ordering([(Nom, Order::Asc)]))
}

pub fn site(site: AdminSite) -> AdminSite {
    site.register(signalements())
        .register(tentatives())
        .register(parties())
        .register(joueurs())
        .register(niveaux())
        .register(coffres())
}
