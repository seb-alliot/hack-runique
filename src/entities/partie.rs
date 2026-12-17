use runique::prelude::*;

// Le passage d'un joueur sur un niveau : `reussie_le` rempli, il est réussi.
model! {
    Partie,
    table: "partie",
    pk: id => Pk,
    {
        joueur_id:    Pk [required],
        niveau_id:    Pk [required],
        commencee_le: datetime [required],
        reussie_le:   datetime [nullable],
        duree:        int [nullable],
        essais:       int [default: 0],
        points:       int [default: 0],
        attaque:      textarea [nullable, rows: 6],
    },
    relations: {
        belongs_to: Joueur via joueur_id [cascade],
        belongs_to: Niveau via niveau_id [cascade],
    },
    meta: { unique_together: [(joueur_id, niveau_id)] },
}
