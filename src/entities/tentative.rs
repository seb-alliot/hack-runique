use runique::prelude::*;

// Les attaques envoyées aux niveaux protégés par Runique, ratées comprises.
model! {
    Tentative,
    table: "tentative",
    pk: id => Pk,
    enums: {
        Suite: [Ratee: "Ratée", Reussie: "Réussie", Signalee: "Signalée par le joueur"],
    },
    {
        joueur_id: Pk [required],
        niveau_id: Pk [required],
        saisie:    textarea [required, rows: 10],
        suite:     choice [enum(Suite), required],
        cree_le:   datetime [auto_now],
    },
    relations: {
        belongs_to: Joueur via joueur_id [cascade],
        belongs_to: Niveau via niveau_id [cascade],
    },
}
