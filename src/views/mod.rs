pub mod compte;
pub mod niveau;
pub mod pages;
pub mod runique_reel;

use runique::prelude::*;

use crate::{entities::joueur, progression};

/// Le joueur connecté ; `None` pour un visiteur.
pub async fn joueur_connecte(request: &Request) -> AppResult<Option<joueur::Model>> {
    match request.user.as_ref() {
        Some(compte) => Ok(Some(
            progression::joueur_du_compte(&request.engine.db, compte.id).await?,
        )),
        None => Ok(None),
    }
}

pub fn introuvable(request: &Request) -> Box<AppError> {
    let chemin = request.path_params.values().cloned().collect::<Vec<_>>();
    Box::new(AppError::new(ErrorContext::not_found(&chemin.join("/"))))
}

pub fn vers(adresse: &str) -> Response {
    Redirect::to(adresse).into_response()
}
