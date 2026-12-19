use runique::prelude::migrations_table;
use sea_orm_migration::prelude::*;
mod m20261217_141526_create_suite_enum;
mod m20261217_141526_create_coffre_table;
mod m20261217_141526_create_joueur_table;
mod m20261217_141526_create_niveau_table;
mod m20261217_141526_create_partie_table;
mod m20261217_141526_create_tentative_table;
mod m20261217_152106_create_signalement_table;
mod m20261217_202423_alter_joueur_table;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(migrations_table::EihwazUsersMigration),
            Box::new(migrations_table::EihwazSessionsMigration),
            Box::new(migrations_table::AdminTableMigration),
            Box::new(migrations_table::EihwazHistoryMigration),
            Box::new(migrations_table::EihwazResetTokensMigration),
            Box::new(migrations_table::EihwazIndexesMigration),
            Box::new(runique_cli::table_runique::eihwaz_migration::EihwazMigrationMigration),
            Box::new(m20261217_141526_create_suite_enum::Migration),
            Box::new(m20261217_141526_create_coffre_table::Migration),
            Box::new(m20261217_141526_create_joueur_table::Migration),
            Box::new(m20261217_141526_create_niveau_table::Migration),
            Box::new(m20261217_141526_create_partie_table::Migration),
            Box::new(m20261217_141526_create_tentative_table::Migration),
            Box::new(m20261217_152106_create_signalement_table::Migration),
            Box::new(m20261217_202423_alter_joueur_table::Migration),
        ]
    }
}
