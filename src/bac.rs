//! Le bac à sable : une administration Runique à part, cible des derniers
//! niveaux Administration et Délégation. Même programme que le site, lancé avec
//! `HACK_BAC=1`, mais sa base ne contient aucun vrai compte et sa configuration
//! aucun secret du site. Il s'arrête au bout d'une heure ; Docker le relance
//! avec une base neuve.
use runique::{
    admin::AdminSite,
    app::{builder::RuniqueAppBuilder, staging::AdminStaging},
    auth::permissions::{group, group_rights, user_groups},
    config::env::env_flag,
    middleware::rate_limit::RateLimiter,
    prelude::{
        runique_users::{ActiveModel as NouveauCompte, Entity as Compte},
        *,
    },
};
use sea_orm::{PaginatorTrait, TransactionTrait};

use crate::{admin, drapeaux, entities::coffre};

const ADRESSE: &str = "https://bac.hack-runique.com";
const DUREE: std::time::Duration = std::time::Duration::from_secs(3_600);

// Publiés dans l'énoncé du niveau, et sur la page d'accueil du bac à sable.
const DELEGUE: (&str, &str) = ("delegue", "Delegue-Bac-1");
const LECTRICE: (&str, &str) = ("lectrice", "Lectrice-Bac-1");

pub fn demande() -> bool {
    env_flag("HACK_BAC", false)
}

/// Le contenu de `bac.env`, écrit par `lancer.sh` : les deux flags déjà
/// calculés, sans la clé qui donne tous les autres.
pub fn reglages() -> String {
    format!(
        "HACK_BAC=1\nSECRET_KEY={}{}\nHACK_FLAG_DELEGATION={}\nHACK_FLAG_ADMIN={}\n",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple(),
        drapeaux::flag_commun("delegation"),
        drapeaux::flag_commun("admin"),
    )
}

pub async fn lancer(config: RuniqueConfig) -> Result<(), Box<dyn std::error::Error>> {
    let flag_delegation = std::env::var("HACK_FLAG_DELEGATION")?;
    let flag_admin = std::env::var("HACK_FLAG_ADMIN")?;
    let db = DatabaseConfig::from_env()?.build().connect().await?;
    preparer(&db, &flag_delegation, &flag_admin).await?;

    tokio::spawn(async {
        tokio::time::sleep(DUREE).await;
        tracing::info!("bac à sable remis à zéro");
        // Un code d'erreur : `restart: on-failure` ne relance que sur un échec.
        std::process::exit(1);
    });

    RuniqueAppBuilder::new(config)
        .routes(urlpatterns! {
            "/" => view!{ accueil }, name = "accueil",
        })
        .with_lang("fr")
        .with_public_url(ADRESSE)
        .with_database(db)
        .statics()
        .middleware(|m| {
            m.with_session_memory_limit(8 * 1024 * 1024, 16 * 1024 * 1024)
                .with_allowed_hosts(|h| {
                    h.host("bac.hack-runique.com")
                        .host("127.0.0.1:3101")
                        .host("localhost:3101")
                })
                .with_csp(|c| c.policy(SecurityPolicy::strict()))
        })
        .with_admin(administration)
        .build()
        .await
        .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?
        .run()
        .await?;
    Ok(())
}

/// Pas de blocage par identifiant : les comptes sont partagés, un joueur
/// fermerait la porte aux autres. La limite par adresse suffit.
fn administration(admin: AdminStaging) -> AdminStaging {
    admin
        .site_title("Bac à sable")
        .path("/administration/")
        .view_site_url("/")
        .with_rate_limiter(RateLimiter::new().max_requests(20).retry_after(600))
        .page_size(25)
        .site(|site: AdminSite| site.register(admin::coffres()))
}

async fn accueil(mut request: Request) -> AppResult<Response> {
    context_update!(request => {
        "title" => "Bac à sable",
        "site" => crate::ADRESSE,
        "comptes" => &[DELEGUE, LECTRICE],
    });
    request.render("bac.html")
}

/// Les comptes, le groupe et les coffres. Refuse une base qui a déjà d'autres
/// comptes : y créer un administrateur au mot de passe publié l'ouvrirait.
async fn preparer(
    db: &DatabaseConnection,
    flag_delegation: &str,
    flag_admin: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if search!(Compte).into_select().count(db).await? > 0 {
        return Err("HACK_BAC=1 demande une base vide, sans aucun compte".into());
    }

    // Un administrateur suppose un dirigeant actif. Personne n'a son mot de passe.
    let inconnu = format!("{}{}", Uuid::new_v4(), Uuid::new_v4());
    let mut directrice = compte("directrice", &inconnu)?;
    directrice.is_dirigeant = Set(true);
    let mut delegue = compte(DELEGUE.0, DELEGUE.1)?;
    delegue.is_admin = Set(true);
    let lectrice = compte(LECTRICE.0, LECTRICE.1)?;

    let txn = db.begin().await?;
    directrice.insert(&txn).await?;
    let delegue = delegue.insert(&txn).await?.id;
    let lectrice = lectrice.insert(&txn).await?.id;

    let lecteurs = group::ActiveModel {
        nom: Set("lecteurs".to_string()),
        is_staff: Set(true),
        is_active: Set(true),
        responsable_id: Set(delegue),
        ..Default::default()
    }
    .insert(&txn)
    .await?
    .id;
    user_groups::ActiveModel {
        user_id: Set(lectrice),
        groupe_id: Set(lecteurs),
    }
    .insert(&txn)
    .await?;

    // Le délégué règle les droits de son groupe, dans la limite des siens. La
    // colonne `secret` n'est donnée à personne.
    let sur_le_groupe = group_rights::ActiveModel {
        can_read_own: Set(true),
        can_update_own: Set(true),
        ..droit("groupes", "")
    };
    let mut droits = vec![
        group_rights::ActiveModel {
            user_id: Set(Some(delegue)),
            ..sur_le_groupe
        },
        group_rights::ActiveModel {
            user_id: Set(Some(delegue)),
            ..lire("coffre", "")
        },
        group_rights::ActiveModel {
            groupe_id: Set(Some(lecteurs)),
            ..lire("coffre", "")
        },
        group_rights::ActiveModel {
            groupe_id: Set(Some(lecteurs)),
            ..lire("coffre", "nom")
        },
    ];
    for (table, colonne) in [
        ("groupes", "nom"),
        ("groupes", "is_staff"),
        ("groupes", "is_active"),
        ("groupes", "responsable_id"),
        ("coffre", "nom"),
        ("coffre", "ouvert"),
    ] {
        droits.push(group_rights::ActiveModel {
            user_id: Set(Some(delegue)),
            ..lire(table, colonne)
        });
    }
    for droit in droits {
        droit.insert(&txn).await?;
    }

    for (nom, secret, ouvert) in [
        ("accueil", "Rien à cacher ici.", true),
        ("tresor", flag_delegation, false),
        ("forteresse", flag_admin, false),
    ] {
        coffre::ActiveModel {
            nom: Set(nom.to_string()),
            secret: Set(secret.to_string()),
            ouvert: Set(ouvert),
            ..Default::default()
        }
        .insert(&txn)
        .await?;
    }
    txn.commit().await?;
    Ok(())
}

fn compte(identifiant: &str, passe: &str) -> Result<NouveauCompte, String> {
    let maintenant = Utc::now().naive_utc();
    Ok(NouveauCompte {
        username: Set(identifiant.to_string()),
        email: Set(format!("{identifiant}@bac.invalid")),
        password: Set(hash(passe)?),
        is_active: Set(true),
        is_superuser: Set(false),
        is_dirigeant: Set(false),
        is_admin: Set(false),
        activated_at: Set(Some(maintenant)),
        ..Default::default()
    })
}

/// Une ligne de droits sans aucun droit. `colonne` vide : la table entière.
fn droit(table: &str, colonne: &str) -> group_rights::ActiveModel {
    group_rights::ActiveModel {
        resource_key: Set(table.to_string()),
        colonne: Set(colonne.to_string()),
        can_create: Set(false),
        can_read: Set(false),
        can_read_own: Set(false),
        can_update: Set(false),
        can_update_own: Set(false),
        can_delete: Set(false),
        can_delete_own: Set(false),
        ..Default::default()
    }
}

fn lire(table: &str, colonne: &str) -> group_rights::ActiveModel {
    group_rights::ActiveModel {
        can_read: Set(true),
        ..droit(table, colonne)
    }
}
