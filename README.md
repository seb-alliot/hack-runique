# hack-runique

Un site de défis de sécurité construit avec Runique. 16 thèmes, 56 niveaux : 41 volontairement troués, et un dernier par thème, sauf Délégation, protégé par Runique, sans faille laissée exprès.

## Lancer

Les commandes se lancent depuis ce dossier. Runique vient de la branche `main` de son dépôt GitHub : `cargo update -p runique` pour prendre la dernière version.

```sh
runique makemigrations
runique migration up
runique create-superuser
cargo run
```

Le site répond sur <http://127.0.0.1:3100>. Pour une autre machine, copier `.env.example` en `.env` et remplir `SECRET_KEY` et `HACK_FLAG_KEY` avec `openssl rand -hex 32`.

Les tests : `cargo test`.

## Organisation

- `src/failles/` : le code troué, en Rust pur. Il ne touche ni la base, ni le disque, ni le réseau.
- `src/views/runique_reel.rs` : les derniers niveaux, contre les vraies protections de Runique.
- `src/catalogue.rs` : les thèmes et leurs textes, copiés en base au premier démarrage. Un texte changé ici n'est pas recopié : le modifier dans l'administration.
- `src/progression.rs` : joueurs, parties, classements.
