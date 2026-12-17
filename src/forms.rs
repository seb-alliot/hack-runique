//! Les formulaires du site et ceux des niveaux protégés par Runique.
use runique::prelude::*;
use serde::Serialize;

use crate::technos::{INCONNUE, TECHNOS};

/// Un formulaire sans modèle : sa structure et ses champs.
macro_rules! formulaire {
    ($(#[$doc:meta])* $nom:ident, |$form:ident| $champs:block) => {
        $(#[$doc])*
        #[derive(Serialize, Debug, Clone)]
        #[serde(transparent)]
        pub struct $nom {
            pub form: Forms,
        }

        impl FormAccess for $nom {
            fn register_fields($form: &mut Forms) $champs
            impl_form_access!();
        }
    };
}

formulaire!(ConnexionForm, |form| {
    form.field(&TextField::text("username").label("Identifiant").required());
    // `no_hash` : comparé tel que saisi par `authenticate_user`.
    form.field(
        &TextField::password("password")
            .label("Mot de passe")
            .no_hash()
            .required(),
    );
});
impl RuniqueForm for ConnexionForm {}

formulaire!(FlagForm, |form| {
    form.field(
        &TextField::text("flag")
            .label("Flag")
            .placeholder("HACK{…}")
            .max_length(80, "Un flag est plus court.")
            .required(),
    );
});
impl RuniqueForm for FlagForm {}

formulaire!(
    /// Une faille de Runique que le site ne peut pas constater lui-même.
    SignalementForm,
    |form| {
        form.field(
            &TextField::textarea("recit")
                .label("Ce que vous avez envoyé, et ce qui s'est passé")
                .min_length(30, "Donnez assez de détails pour rejouer l'attaque.")
                .max_length(4000, "4 000 caractères au plus.")
                .required(),
        );
    }
);
impl RuniqueForm for SignalementForm {}

formulaire!(
    /// Une faille dans une des technologies du site.
    FailleForm,
    |form| {
        let mut techno = ChoiceField::new("techno").label("Où est la faille ?");
        for t in TECHNOS.iter() {
            let nom = t.avec_version();
            techno = techno.add_choice(&nom, &nom);
        }
        form.field(&techno.add_choice(INCONNUE, INCONNUE).required());
        form.field(
            &TextField::textarea("recit")
                .label("Ce que vous avez envoyé, et ce qui s'est passé")
                .min_length(30, "Donnez assez de détails pour rejouer l'attaque.")
                .max_length(4000, "4 000 caractères au plus.")
                .required(),
        );
    }
);
impl RuniqueForm for FailleForm {}

formulaire!(RicheForm, |form| {
    form.field(
        &TextField::richtext("saisie")
            .label("Commentaire")
            .max_length(2000, "2 000 caractères au plus.")
            .required(),
    );
});
impl RuniqueForm for RicheForm {}

formulaire!(TexteForm, |form| {
    form.field(
        &TextField::text("saisie")
            .label("Votre saisie")
            .max_length(500, "500 caractères au plus.")
            .required(),
    );
});
impl RuniqueForm for TexteForm {}

formulaire!(CommandeForm, |form| {
    form.field(
        &NumericField::integer("quantite")
            .label("Quantité")
            .min(1.0, "Au moins 1.")
            .max(10.0, "Au plus 10.")
            .required(),
    );
    form.field(
        &TextField::text("devise")
            .label("Devise")
            .max_length(60, "60 caractères au plus.")
            .required(),
    );
});
impl RuniqueForm for CommandeForm {}

formulaire!(ImageForm, |form| {
    form.field(
        &MediaField::image("image")
            .label("Image")
            .max_size(FileSize::mb(2))
            .max_files(1)
            .max_dimensions(4000, 4000)
            .required(),
    );
});
impl RuniqueForm for ImageForm {}

formulaire!(ProfilForm, |form| {
    form.field(
        &TextField::text("pseudo")
            .label("Pseudo affiché aux autres")
            .required(),
    );
    form.field(&BooleanField::new("au_classement").label("Apparaître au classement"));
    form.field(&BooleanField::new("chrono").label("Participer au classement des temps"));
});

#[async_trait]
impl RuniqueForm for ProfilForm {
    async fn clean(&mut self) -> Result<(), StrMap> {
        let pseudo = self.cleaned::<String>("pseudo").unwrap_or_default();
        nom_valide(pseudo.trim(), 30)
            .map_err(|message| StrMap::from([("pseudo".to_string(), message)]))
    }
}

formulaire!(SuppressionForm, |form| {
    form.field(
        &TextField::password("password")
            .label("Mot de passe")
            .no_hash()
            .required(),
    );
});
impl RuniqueForm for SuppressionForm {}

/// Lettres sans accent, chiffres, `-` et `_`, de 3 à `max` caractères.
fn nom_valide(nom: &str, max: usize) -> Result<(), String> {
    let permis = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if (3..=max).contains(&nom.len()) && nom.chars().all(permis) {
        Ok(())
    } else {
        Err(format!(
            "De 3 à {max} caractères : lettres sans accent, chiffres, « - » et « _ »."
        ))
    }
}

#[form(schema = runique_users, fields = [username, email, password])]
pub struct InscriptionForm;

#[async_trait]
impl RuniqueForm for InscriptionForm {
    fn customize(form: &mut Forms) {
        form.field_label("username", "Identifiant de connexion, jamais affiché")
            .field_label("email", "Courriel")
            .field_label("password", "Mot de passe");
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let identifiant = self.cleaned::<String>("username").unwrap_or_default();
        let passe = self.cleaned::<String>("password").unwrap_or_default();
        let mut erreurs = StrMap::new();
        if let Err(message) = nom_valide(identifiant.trim(), 40) {
            erreurs.insert("username".to_string(), message);
        }
        // Les règles de la réinitialisation de Runique.
        let complet = passe.chars().count() >= 10
            && passe.chars().any(char::is_uppercase)
            && passe.chars().any(char::is_lowercase)
            && passe.chars().any(|c| c.is_ascii_digit())
            && passe.chars().any(|c| !c.is_alphanumeric());
        if !complet {
            erreurs.insert(
                "password".to_string(),
                "10 caractères au moins, avec une majuscule, une minuscule, un chiffre et un caractère spécial.".to_string(),
            );
        }
        if erreurs.is_empty() {
            Ok(())
        } else {
            Err(erreurs)
        }
    }
}

impl InscriptionForm {
    /// Crée le compte, inactif. `activer` l'active dans la même transaction.
    pub async fn creer(&self, db: &ADb, activer: bool) -> Result<runique_users::Model, DbErr> {
        use sea_orm::TransactionTrait;

        let maintenant = Utc::now().naive_utc();
        let compte = runique_users::ActiveModel {
            username: Set(self.cleaned::<String>("username").unwrap_or_default()),
            email: Set(self.cleaned::<String>("email").unwrap_or_default()),
            password: Set(self.cleaned::<String>("password").unwrap_or_default()),
            is_active: Set(false),
            is_superuser: Set(false),
            is_dirigeant: Set(false),
            is_admin: Set(false),
            created_at: Set(Some(maintenant)),
            updated_at: Set(Some(maintenant)),
            ..Default::default()
        };
        let txn = TransactionTrait::begin(db).await?;
        let mut compte = compte.insert(&txn).await?;
        if activer {
            compte = BuiltinUserEntity::activate_account(&txn, compte.id)
                .await?
                .ok_or_else(|| DbErr::Custom("compte déjà activé".into()))?;
        }
        txn.commit().await?;
        Ok(compte)
    }
}
