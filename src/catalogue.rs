//! Les thèmes et leurs niveaux. Les textes sont copiés en base au premier
//! démarrage, où l'administration les modifie ; le code montré et les champs
//! restent ici, avec les moteurs dont ils dépendent.
use serde::Serialize;

#[derive(Serialize)]
pub struct Theme {
    pub slug: &'static str,
    pub titre: &'static str,
    pub resume: &'static str,
    /// Ce que fait Runique, montré au dernier niveau.
    pub protection: &'static str,
    #[serde(skip)]
    pub niveaux: &'static [Fiche],
    /// L'énoncé du dernier niveau. Vide, ce niveau n'est pas créé.
    #[serde(skip)]
    pub defi: &'static str,
}

pub struct Fiche {
    pub titre: &'static str,
    pub enonce: &'static str,
    pub indice: &'static str,
    /// Le code fautif, montré au joueur.
    pub code: &'static str,
    pub champs: &'static [Champ],
}

#[derive(Serialize)]
pub struct Champ {
    pub nom: &'static str,
    pub libelle: &'static str,
    pub defaut: &'static str,
    /// `text`, `textarea` ou `hidden`.
    pub genre: &'static str,
}

const fn texte(nom: &'static str, libelle: &'static str, defaut: &'static str) -> Champ {
    Champ {
        nom,
        libelle,
        defaut,
        genre: "text",
    }
}

const fn zone(nom: &'static str, libelle: &'static str) -> Champ {
    Champ {
        nom,
        libelle,
        defaut: "",
        genre: "textarea",
    }
}

const fn cache(nom: &'static str, defaut: &'static str) -> Champ {
    Champ {
        nom,
        libelle: "",
        defaut,
        genre: "hidden",
    }
}

pub fn theme(slug: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.slug == slug)
}

impl Theme {
    /// La fiche d'un niveau cassable ; `None` pour le dernier.
    pub fn fiche(&self, numero: i32) -> Option<&'static Fiche> {
        usize::try_from(numero - 1)
            .ok()
            .and_then(|rang| self.niveaux.get(rang))
    }

    pub fn dernier(&self) -> i32 {
        self.niveaux.len() as i32 + 1
    }
}

pub const THEMES: &[Theme] = &[
    Theme {
        slug: "xss",
        titre: "Scripts injectés (XSS)",
        resume: "Faire exécuter votre script par le navigateur d'un autre.",
        protection: "Tera échappe chaque valeur affichée, et un champ `richtext` est nettoyé par une liste de balises autorisées.",
        defi: "Le même commentaire passe par un vrai champ `richtext` de Runique. Trouvez un texte qui s'exécute encore après le nettoyage.",
        niveaux: &[
            Fiche {
                titre: "Aucun filtre",
                enonce: "Le modérateur lit chaque commentaire publié. Faites tourner un script dans son navigateur.",
                indice: "Une balise `<script>` suffit.",
                code: "format!(\"<p>{commentaire}</p>\")",
                champs: &[zone("commentaire", "Commentaire")],
            },
            Fiche {
                titre: "La balise retirée",
                enonce: "Le site retire maintenant `<script>` et `</script>`.",
                indice: "HTML ne distingue pas les majuscules. Le filtre, si.",
                code: "commentaire.replace(\"<script>\", \"\").replace(\"</script>\", \"\")",
                champs: &[zone("commentaire", "Commentaire")],
            },
            Fiche {
                titre: "La liste noire",
                enonce: "`<script`, `onerror`, `onload` et `onclick` sont refusés, quelle que soit la casse.",
                indice: "Il existe des dizaines d'attributs `on…`, et les liens savent aussi exécuter du code.",
                code: "[\"<script\", \"onerror\", \"onload\", \"onclick\"]\n    .iter()\n    .any(|interdit| texte.to_lowercase().contains(interdit))",
                champs: &[zone("commentaire", "Commentaire")],
            },
        ],
    },
    Theme {
        slug: "csp",
        titre: "Politique de contenu (CSP)",
        resume: "Le HTML passe, mais le navigateur a des consignes. Trouvez celle qui manque.",
        protection: "Runique envoie une politique stricte : scripts du site seulement, nonce tiré au sort à chaque requête, `base-uri 'self'`.",
        defi: "Votre HTML est affiché tel quel, sans échappement, dans une page protégée par la seule CSP de Runique. Faites-y exécuter un script, puis signalez comment.",
        niveaux: &[
            Fiche {
                titre: "Tout le monde est invité",
                enonce: "La page affiche votre HTML sans filtre, avec la politique `script-src *`.",
                indice: "Les scripts écrits dans la page sont bloqués. Ceux qui viennent d'une adresse, non.",
                code: "Content-Security-Policy: script-src *",
                champs: &[zone("page", "HTML de la page")],
            },
            Fiche {
                titre: "Le nonce oublié",
                enonce: "Seuls les scripts portant le bon nonce s'exécutent. Il n'a pas changé depuis la mise en ligne.",
                indice: "Un nonce s'écrit dans l'attribut `nonce` de la balise.",
                code: "Content-Security-Policy: script-src 'nonce-r4nd0m'",
                champs: &[zone("page", "HTML de la page")],
            },
            Fiche {
                titre: "L'adresse de base",
                enonce: "Le nonce change enfin à chaque requête. Plus bas, la page charge son propre script : `<script nonce=… src=\"js/app.js\">`.",
                indice: "`js/app.js` est une adresse relative. Relative à quoi ?",
                code: "Content-Security-Policy: script-src 'nonce-<aléatoire>'",
                champs: &[zone("page", "HTML de la page")],
            },
        ],
    },
    Theme {
        slug: "sql",
        titre: "Injection SQL",
        resume: "Entrer avec le compte admin sans connaître son code.",
        protection: "L'ORM envoie la requête d'un côté et les valeurs de l'autre : une saisie ne devient jamais du SQL.",
        defi: "Cette recherche interroge la vraie base du site par l'ORM. Elle ne rend que les coffres ouverts, comme `demo`. Faites-en sortir un fermé.",
        niveaux: &[
            Fiche {
                titre: "Collé dans la requête",
                enonce: "La saisie est collée dans la requête. Connectez-vous en tant qu'`admin`.",
                indice: "Une apostrophe ferme le texte, `--` met la suite en commentaire.",
                code: "format!(\"… WHERE pseudo = '{pseudo}' AND code = '{code}'\")",
                champs: &[texte("pseudo", "Pseudo", ""), texte("code", "Code", "")],
            },
            Fiche {
                titre: "Plus de commentaires",
                enonce: "`--` et `#` sont maintenant refusés.",
                indice: "Rendez la condition vraie en laissant l'apostrophe finale à sa place.",
                code: "if saisie.contains(\"--\") || saisie.contains('#') { refuser() }",
                champs: &[texte("pseudo", "Pseudo", ""), texte("code", "Code", "")],
            },
            Fiche {
                titre: "Ni OR ni espaces",
                enonce: "`OR` et les espaces sont refusés à leur tour.",
                indice: "Dans ce moteur, comme dans MySQL, `OR` a un synonyme fait de deux signes.",
                code: "if saisie.to_lowercase().contains(\"or\") || saisie.contains(' ') { refuser() }",
                champs: &[texte("pseudo", "Pseudo", ""), texte("code", "Code", "")],
            },
        ],
    },
    Theme {
        slug: "acces",
        titre: "Droits d'accès",
        resume: "Lire un document qui n'est pas à vous.",
        protection: "La vue vérifie le rang du compte relu en base à chaque requête, puis filtre les lignes dans la requête elle-même.",
        defi: "Le coffre `direction` existe vraiment, à l'adresse `/coffre/direction`. Il ne s'ouvre qu'à un superutilisateur. Son flag est dedans.",
        niveaux: &[
            Fiche {
                titre: "Le numéro d'à côté",
                enonce: "Votre dossier porte le numéro 1043. Celui de la direction est dans la même série.",
                indice: "Les numéros vont de 1040 à 1047.",
                code: "Dossier::trouver(numero) // à qui est-il ?",
                champs: &[texte("dossier", "Numéro de dossier", "1043")],
            },
            Fiche {
                titre: "La référence illisible",
                enonce: "Les numéros ont été remplacés par des références « impossibles à deviner ». La vôtre est déjà remplie.",
                indice: "Décodez la vôtre en base64.",
                code: "let reference = base64(format!(\"dossier-{numero}\"));",
                champs: &[texte("reference", "Référence", "ZG9zc2llci0xMDQz")],
            },
        ],
    },
    Theme {
        slug: "formulaires",
        titre: "Formulaires",
        resume: "Envoyer autre chose que ce que la page propose.",
        protection: "Un formulaire Runique ne lit que ses champs déclarés, et vérifie chaque borne et chaque choix côté serveur.",
        defi: "Ce vrai formulaire accepte une quantité de 1 à 10 et une devise de 60 caractères. Faites passer une autre quantité, ou un champ `role`.",
        niveaux: &[
            Fiche {
                titre: "Le prix dans la page",
                enonce: "Vous avez 10 pièces. L'objet en coûte 900. Achetez-le.",
                indice: "Regardez le code source du formulaire, champs cachés compris.",
                code: "let total = recu.quantite * recu.prix;",
                champs: &[texte("quantite", "Quantité", "1"), cache("prix", "900")],
            },
            Fiche {
                titre: "Une drôle de quantité",
                enonce: "Le prix est désormais lu côté serveur : 900 pièces.",
                indice: "Combien coûte un nombre négatif d'objets ?",
                code: "if quantite * 900 <= solde { accepter() }",
                champs: &[texte("quantite", "Quantité", "1")],
            },
            Fiche {
                titre: "Le champ en trop",
                enonce: "Le profil a un pseudo, une devise et un `role`, qui n'est pas proposé. Devenez `admin`.",
                indice: "Le serveur enregistre tout champ dont le nom existe. Ajoutez-en un avec les outils du navigateur.",
                code: "for (nom, valeur) in recu { profil.ecrire(nom, valeur); }",
                champs: &[texte("devise", "Devise", "")],
            },
        ],
    },
    Theme {
        slug: "csrf",
        titre: "Requêtes forgées (CSRF)",
        resume: "Faire agir quelqu'un à son insu, avec un simple lien.",
        protection: "Toute requête qui modifie quelque chose doit porter un jeton propre à la session. Un autre site ne peut pas le lire.",
        defi: "Ce formulaire n'accepte que le jeton de votre session. Faites-le accepter avec un jeton absent, ancien ou emprunté à une autre session.",
        niveaux: &[
            Fiche {
                titre: "Un lien pour la trésorière",
                enonce: "La trésorière est connectée à banque.example et ouvre tout ce qu'on lui envoie. Un virement se fait à l'adresse `/banque/virement`, avec `vers` et `montant`.",
                indice: "Une adresse transporte des paramètres : `?vers=…&montant=…`.",
                code: "get(\"/banque/virement\") // avec la session de qui ouvre le lien",
                champs: &[texte("lien", "Lien envoyé", "https://banque.example/")],
            },
            Fiche {
                titre: "D'où venez-vous ?",
                enonce: "La banque vérifie maintenant la page d'où vient le clic. Vous choisissez où héberger la vôtre.",
                indice: "Où doit se trouver `banque.example` dans l'adresse ? Le code ne le précise pas.",
                code: "if !referer.contains(\"banque.example\") { refuser() }",
                champs: &[
                    texte("lien", "Lien envoyé", "https://banque.example/"),
                    texte("page", "Adresse de votre page", "https://pirate.example/"),
                ],
            },
        ],
    },
    Theme {
        slug: "sessions",
        titre: "Sessions",
        resume: "Changer de rôle en modifiant son propre cookie.",
        protection: "Le cookie ne contient qu'un identifiant. La session reste en base, chiffrée, et le compte est relu à chaque requête.",
        defi: "Votre session Runique contient une clé `role_epreuve` qui vaut `visiteur`. Faites-la changer.",
        niveaux: &[
            Fiche {
                titre: "Le badge",
                enonce: "À l'entrée, le serveur vous a remis un badge, dans le cookie `epreuve`. Entrez avec le rôle `admin`.",
                indice: "Décodez le cookie en base64, modifiez, encodez, puis renvoyez.",
                code: "let role = base64_decode(cookie(\"epreuve\"));",
                champs: &[],
            },
            Fiche {
                titre: "Le badge signé",
                enonce: "Le badge se termine maintenant par une signature. Entrez quand même avec le rôle `admin`.",
                indice: "La signature n'utilise aucun secret : vous pouvez la calculer vous-même.",
                code: "fn signature(texte: &str) -> u32 {\n    texte.bytes().map(u32::from).sum::<u32>() % 1000\n}",
                champs: &[],
            },
        ],
    },
    Theme {
        slug: "connexion",
        titre: "Connexion",
        resume: "Trouver un code en les essayant tous.",
        protection: "`LoginGuard` compte les échecs sur le serveur et bloque le compte au cinquième, pendant cinq minutes.",
        defi: "Un code à 6 chiffres, protégé par un vrai `LoginGuard` : cinq essais, puis cinq minutes d'attente. Trouvez-le, ou contournez le compteur.",
        niveaux: &[
            Fiche {
                titre: "Mille possibilités",
                enonce: "Un code à trois chiffres, sans limite d'essais. Un script ira plus vite que vous : `?jouer=1&code=000` fonctionne aussi dans l'adresse.",
                indice: "Une boucle de 000 à 999 avec votre cookie de session.",
                code: "if code == attendu { entrer() } else { \"Code incorrect\" }",
                champs: &[texte("code", "Code", "000")],
            },
            Fiche {
                titre: "Cinq essais",
                enonce: "Au bout de cinq erreurs, le compte est bloqué. Le compteur est rangé dans le cookie `epreuve`.",
                indice: "Un cookie est sur votre machine. Vous en faites ce que vous voulez.",
                code: "if cookie(\"epreuve\") >= 5 { bloquer() }",
                champs: &[texte("code", "Code", "000")],
            },
        ],
    },
    Theme {
        slug: "redirections",
        titre: "Redirections",
        resume: "Se servir d'un lien du site pour envoyer la victime ailleurs.",
        protection: "Un middleware lit chaque redirection comme un navigateur la lirait, et répond 400 si elle sort des hôtes autorisés.",
        defi: "Cette page redirige vraiment vers l'adresse donnée. Faites arriver votre navigateur sur un autre site, puis signalez l'adresse.",
        niveaux: &[
            Fiche {
                titre: "Où vous voulez",
                enonce: "Après la connexion, le site renvoie vers l'adresse `suite`. Envoyez la victime sur pirate.example.",
                indice: "Une adresse complète commence par `https://`.",
                code: "Redirect::to(suite)",
                champs: &[texte("suite", "Suite", "/themes")],
            },
            Fiche {
                titre: "Commence par /",
                enonce: "Seules les adresses commençant par `/` sont acceptées.",
                indice: "Une adresse peut reprendre le protocole de la page en cours et ne donner que l'hôte.",
                code: "if suite.starts_with('/') { Redirect::to(suite) }",
                champs: &[texte("suite", "Suite", "/themes")],
            },
            Fiche {
                titre: "Mais pas par //",
                enonce: "`//` est refusé au début.",
                indice: "Pour un navigateur, `\\` et `/` se valent dans une adresse web.",
                code: "if suite.starts_with('/') && !suite.starts_with(\"//\") { Redirect::to(suite) }",
                champs: &[texte("suite", "Suite", "/themes")],
            },
        ],
    },
    Theme {
        slug: "hotes",
        titre: "Hôtes",
        resume: "Faire envoyer à la victime un lien qui mène chez vous.",
        protection: "Les liens partent de l'adresse publique écrite dans la configuration, et une requête pour un hôte inconnu est refusée.",
        defi: "Voici l'adresse dont Runique se sert pour ses courriels. Faites-la changer avec les en-têtes de votre requête.",
        niveaux: &[
            Fiche {
                titre: "L'en-tête cru sur parole",
                enonce: "Le lien de réinitialisation est construit avec l'en-tête `X-Forwarded-Host`. Faites-le pointer vers pirate.example.",
                indice: "Avec curl : `-H 'X-Forwarded-Host: pirate.example'`, et votre cookie de session. L'adresse accepte `?jouer=1`.",
                code: "let hote = entete(\"X-Forwarded-Host\");\nformat!(\"https://{hote}/reinitialiser/{jeton}\")",
                champs: &[],
            },
            Fiche {
                titre: "Doit contenir le nom du site",
                enonce: "L'en-tête doit maintenant contenir `hack-runique.com`.",
                indice: "Qui possède `hack-runique.com.pirate.example` ?",
                code: "if hote.contains(\"hack-runique.com\") { envoyer() }",
                champs: &[],
            },
        ],
    },
    Theme {
        slug: "envois",
        titre: "Envoi de fichiers",
        resume: "Déposer un fichier que le serveur exécutera.",
        protection: "`MediaField::image` vérifie l'extension finale, la signature du contenu, la taille et les dimensions.",
        defi: "Un vrai champ image de Runique. Faites accepter un fichier `.php`, `.html` ou `.svg`. Rien n'est conservé après la requête.",
        niveaux: &[
            Fiche {
                titre: "Le type annoncé",
                enonce: "Vous décrivez le fichier envoyé, rien n'est transmis pour de vrai. Le serveur exécute les `.php`. Déposez-en un.",
                indice: "C'est votre navigateur qui annonce le type. Le serveur ne le vérifie pas.",
                code: "if type_annonce.starts_with(\"image/\") { ranger(nom) }",
                champs: &[
                    texte("nom", "Nom du fichier", "photo.png"),
                    texte("type", "Type annoncé", "image/png"),
                ],
            },
            Fiche {
                titre: "L'extension quelque part",
                enonce: "Le nom doit aussi contenir `.png`, `.jpg` ou `.gif`.",
                indice: "Un nom de fichier peut avoir plusieurs extensions.",
                code: "nom.contains(\".png\") || nom.contains(\".jpg\") || nom.contains(\".gif\")",
                champs: &[
                    texte("nom", "Nom du fichier", "photo.png"),
                    texte("type", "Type annoncé", "image/png"),
                ],
            },
            Fiche {
                titre: "Trois extensions interdites",
                enonce: "`.php`, `.html` et `.js` sont refusés à la fin du nom.",
                indice: "D'autres extensions sont exécutées, par le serveur ou par le navigateur.",
                code: "if [\"php\", \"html\", \"js\"].contains(&extension) { refuser() }",
                champs: &[texte("nom", "Nom du fichier", "photo.png")],
            },
        ],
    },
    Theme {
        slug: "statiques",
        titre: "Fichiers servis",
        resume: "Sortir du dossier public pour lire le reste du disque.",
        protection: "Le service de fichiers décode l'adresse, puis refuse tout chemin qui sort de son dossier.",
        defi: "Le fichier `prive/flag.txt` est à côté du dossier `static` que sert le site. Lisez-le en partant de `/static/`. curl garde les `..` avec `--path-as-is`.",
        niveaux: &[
            Fiche {
                titre: "Les archives",
                enonce: "Les bulletins sont dans `/srv/archives`. Lisez `/srv/config/secret.env`.",
                indice: "`..` remonte d'un dossier.",
                code: "lire(format!(\"/srv/archives/{fichier}\"))",
                champs: &[texte("fichier", "Fichier", "bulletin-01.txt")],
            },
            Fiche {
                titre: "Retiré une fois",
                enonce: "`../` est maintenant retiré du nom demandé.",
                indice: "Que reste-t-il de `....//` quand on enlève `../` ?",
                code: "fichier.replace(\"../\", \"\")",
                champs: &[texte("fichier", "Fichier", "bulletin-01.txt")],
            },
            Fiche {
                titre: "Vérifié trop tôt",
                enonce: "Tout nom contenant `..` est refusé. Le nom est ensuite décodé.",
                indice: "Dans une adresse, un point s'écrit aussi `%2e`.",
                code: "if fichier.contains(\"..\") { refuser() }\nlire(url_decode(fichier))",
                champs: &[texte("fichier", "Fichier", "bulletin-01.txt")],
            },
        ],
    },
    Theme {
        slug: "robots",
        titre: "Robots et débit",
        resume: "Voter plus d'une fois.",
        protection: "Un champ piège invisible change de nom à chaque session, et `X-Forwarded-For` n'est lu que s'il vient d'un proxy connu.",
        defi: "Le formulaire contient le champ piège de Runique. Faites-le accepter avec ce champ rempli.",
        niveaux: &[
            Fiche {
                titre: "Un vote par adresse",
                enonce: "Votre adresse IP a déjà voté. Le serveur la lit dans `X-Forwarded-For`.",
                indice: "Cet en-tête, c'est vous qui l'envoyez.",
                code: "let ip = entete(\"X-Forwarded-For\").unwrap_or(ip_connexion);",
                champs: &[],
            },
            Fiche {
                titre: "Le robot invité",
                enonce: "L'en-tête n'est plus cru, mais les moteurs de recherche n'ont pas de limite.",
                indice: "Comment le serveur reconnaît-il Googlebot ?",
                code: "if user_agent.contains(\"Googlebot\") { sans_limite() }",
                champs: &[],
            },
        ],
    },
    Theme {
        slug: "motdepasse",
        titre: "Mots de passe",
        resume: "Prendre le compte d'une autre avec le lien « mot de passe oublié ».",
        protection: "Les jetons sont tirés au sort, valables une heure et une seule fois. Les mots de passe sont hachés en Argon2.",
        defi: "Voici le vrai hachage Argon2 d'un mot de passe de 16 caractères hexadécimaux. Retrouvez-le.",
        niveaux: &[
            Fiche {
                titre: "Le jeton bavard",
                enonce: "Vous avez demandé une réinitialisation et reçu le jeton déjà rempli, fabriqué à partir de votre pseudo. Utilisez celui du compte `directrice`.",
                indice: "Le jeton est en base64.",
                code: "let jeton = base64(pseudo);",
                champs: &[texte("jeton", "Jeton", "")],
            },
            Fiche {
                titre: "Le jeton suivant",
                enonce: "Les jetons ne contiennent plus rien. Votre demande est arrivée juste après celle de `directrice`.",
                indice: "Votre jeton est un numéro. Le sien est le précédent.",
                code: "let jeton = dernier_jeton + 1;",
                champs: &[texte("jeton", "Jeton", "")],
            },
        ],
    },
    Theme {
        slug: "admin",
        titre: "Administration",
        resume: "Entrer là où le public ne va pas.",
        protection: "L'administration de Runique vérifie le rang, le droit sur chaque ressource et le jeton CSRF, avec une limite d'essais à la connexion.",
        defi: "Une administration Runique vous attend à part, sur [bac.hack-runique.com](https://bac.hack-runique.com/administration/). Elle est remise à zéro toutes les heures. Le flag est dans le coffre `forteresse`. Les deux comptes donnés au thème Délégation n'ont pas le droit de le lire.",
        niveaux: &[
            Fiche {
                titre: "La page cachée",
                enonce: "L'administration n'a aucun lien sur le site, donc personne ne la trouvera. Trouvez-la.",
                indice: "Un fichier dit aux moteurs de recherche ce qu'ils ne doivent pas visiter.",
                code: "// pas de lien vers cette page, inutile de la protéger",
                champs: &[texte("chemin", "Chemin demandé", "/")],
            },
            Fiche {
                titre: "Le compte d'installation",
                enonce: "Un mot de passe est demandé, cette fois. Le logiciel vient d'être installé.",
                indice: "Personne n'a changé les identifiants fournis avec le logiciel.",
                code: "creer_compte(\"admin\", \"admin\"); // à changer après l'installation",
                champs: &[
                    texte("identifiant", "Identifiant", ""),
                    texte("passe", "Mot de passe", ""),
                ],
            },
        ],
    },
    Theme {
        slug: "delegation",
        titre: "Délégation",
        resume: "Obtenir un droit que personne ne vous a donné.",
        protection: "Un administrateur ne donne que les droits qu'il a lui-même, et à un groupe dont il répond. Runique règle les droits par table et par colonne, et les relit en base à chaque requête.",
        // Les comptes sont créés par `bac.rs`.
        defi: "Une administration Runique vous attend à part, sur [bac.hack-runique.com](https://bac.hack-runique.com/administration/). Elle est remise à zéro toutes les heures. Deux comptes sont à vous : `delegue` (mot de passe `Delegue-Bac-1`), administrateur et responsable du groupe `lecteurs`, et `lectrice` (mot de passe `Lectrice-Bac-1`), membre de ce groupe. Tous deux voient les coffres, mais pas la colonne `secret`. Le flag est dans celle du coffre `tresor`.",
        niveaux: &[
            Fiche {
                titre: "Donner ce qu'on n'a pas",
                enonce: "Vous êtes membre et responsable du groupe `relecture`, à qui vous pouvez donner des droits. Vous avez `articles:lire` et `articles:modifier`. Ouvrez la liste des comptes.",
                indice: "Un droit s'écrit `table:action`. Le serveur ne regarde pas si vous l'avez.",
                code: "if groupe.responsable == joueur { groupe.ajouter(recu.droit); }",
                champs: &[texte("droit", "Droit à donner", "articles:lire")],
            },
            Fiche {
                titre: "Ses propres lignes",
                enonce: "Votre droit se limite à vos articles. Le 12 est à vous, le 7 est à `directrice`. Modifiez le 7.",
                indice: "Le nom du propriétaire part avec le formulaire, dans un champ caché. Votre pseudo est dans le profil.",
                code: "if recu.proprietaire == joueur.pseudo { article.enregistrer(); }",
                champs: &[
                    texte("article", "Numéro de l'article", "7"),
                    cache("proprietaire", "directrice"),
                ],
            },
            Fiche {
                titre: "La colonne cachée",
                enonce: "Vous pouvez modifier votre fiche, sauf la colonne `prime`, retirée de la page. Donnez-vous une prime d'au moins 1 000.",
                indice: "Ajoutez un champ au formulaire avec les outils du navigateur.",
                code: "page.retirer(\"prime\");\nfiche.enregistrer(recu); // toutes les colonnes",
                champs: &[texte("bureau", "Bureau", "204")],
            },
            Fiche {
                titre: "Le responsable déchu",
                enonce: "Hier, vous étiez administrateur et responsable du groupe `archives`, le seul à lire le coffre. On vous a retiré votre rang et votre place dans le groupe. Rouvrez le coffre.",
                indice: "Qui est encore responsable du groupe `archives` ? Votre pseudo est dans le profil.",
                code: "if groupe.responsable == joueur { groupe.membres.ajouter(recu.membre); }",
                champs: &[
                    texte("groupe", "Groupe", "accueil"),
                    texte("membre", "Membre à ajouter", "lea"),
                ],
            },
        ],
    },
];
