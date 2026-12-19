use runique::prelude::*;

// Ce que les autres voient d'un compte : un pseudo, jamais l'identifiant.
model! {
    Joueur,
    table: "joueur",
    pk: id => Pk,
    {
        compte_id:     Pk [required, unique],
        pseudo:        text [required, unique, max_length: 30],
        au_classement: bool [default: true, label: "Apparaître au classement"],
        chrono:        bool [default: false, label: "Participer au classement des temps"],
        cree_le:       datetime [auto_now],
        derniere_connexion: datetime [nullable],
    },
    relations: {
        belongs_to: eihwaz_users via compte_id [cascade],
    },
}
