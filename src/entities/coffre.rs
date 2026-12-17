use runique::prelude::*;

// De vraies lignes de la base, à atteindre malgré Runique. Une ligne fermée ne
// sort que dans l'administration.
model! {
    Coffre,
    table: "coffre",
    pk: id => Pk,
    {
        nom:    text [required, unique, max_length: 60],
        secret: textarea [required, rows: 3],
        ouvert: bool [default: false],
    },
}
