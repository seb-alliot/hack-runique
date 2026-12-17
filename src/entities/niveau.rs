use runique::prelude::*;

model! {
    Niveau,
    table: "niveau",
    pk: id => Pk,
    {
        theme:    text [required, max_length: 30],
        numero:   int [required, min: 1, max: 20],
        titre:    text [required, max_length: 120],
        enonce:   textarea [required, rows: 8],
        indice:   textarea [required, rows: 3],
        points:   int [required, min: 1, max: 5000],
        runique:  bool [default: false, label: "Protégé par Runique"],
        ouvert:   bool [default: true],
    },
    meta: { unique_together: [(theme, numero)] },
}
