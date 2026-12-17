# hack-runique

Un site de défis de sécurité construit avec Runique. 15 thèmes, 52 niveaux : 37 volontairement troués, et un dernier par thème protégé par Runique, sans faille laissée exprès.

## Lancer

Les commandes se lancent depuis ce dossier, avec le dépôt `runique` à côté.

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

Dans l'administration, « Failles signalées » contient les signalements de la page Technologies, « Attaques contre Runique » contient tout ce qui a été envoyé aux derniers niveaux, et « Parties » la première attaque réussie des autres.

## Avant de mettre en ligne

- Machine ou conteneur à part, utilisateur système dédié, sans accès au réseau local ni à runique.io.
- Mailer configuré dans le `.env` : Runique refuse de démarrer en production sans lui, à cause du mot de passe oublié.
- `RUNIQUE_ENV=prod` et `DEBUG=false`.
- Le proxy ne doit pas réécrire `X-Forwarded-Host`, dont le thème Hôtes a besoin.
- Les mentions légales et la politique de confidentialité restent à écrire.
# hack-runique
