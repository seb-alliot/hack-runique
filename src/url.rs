use runique::prelude::*;

use crate::views::{compte, niveau, pages};

pub fn routes() -> Routes {
    urlpatterns! {
        "/"                => view!{ pages::accueil },     name = "accueil",
        "/themes"          => view!{ pages::themes },      name = "themes",
        "/themes/{slug}"   => view!{ pages::theme },       name = "theme",
        "/classement"      => view!{ pages::classement },  name = "classement",
        "/regles"          => view!{ pages::regles },      name = "regles",
        "/confidentialite" => view!{ pages::confidentialite }, name = "confidentialite",
        "/mentions-legales" => view!{ pages::mentions },   name = "mentions",
        "/coffre/{nom}"    => view!{ pages::coffre },      name = "coffre",
        "/activer/{jeton}" => view!{ compte::activer },    name = "activer",
        "/deconnexion"     => post(compte::deconnexion),   name = "deconnexion",
    }
    // Assez pour les mille codes du thème Connexion, pas pour occuper le serveur.
    .rate_limit(
        "/themes/{slug}/{numero}",
        "niveau",
        view!(niveau::niveau),
        1500,
        300,
        vec![],
    )
    .rate_limit(
        "/connexion",
        "connexion",
        view!(compte::connexion),
        5,
        60,
        vec![Method::POST],
    )
    .rate_limit(
        "/inscription",
        "inscription",
        view!(compte::inscription),
        5,
        600,
        vec![Method::POST],
    )
    .rate_limit(
        "/technologies",
        "technologies",
        view!(pages::technologies),
        10,
        600,
        vec![Method::POST],
    )
    .rate_limit(
        "/profil",
        "profil",
        view!(compte::profil),
        20,
        300,
        vec![Method::POST],
    )
}
