use runique::prelude::*;

// Les failles signalées depuis la page Technologies. Le compte supprimé, le
// signalement reste, sans joueur.
model! {
    Signalement,
    table: "signalement",
    pk: id => Pk,
    {
        joueur_id: Pk [nullable],
        techno:    text [required, max_length: 60, label: "Technologie et version"],
        recit:     textarea [required, rows: 10],
        cree_le:   datetime [auto_now],
    },
    relations: {
        belongs_to: Joueur via joueur_id [set_null],
    },
}
