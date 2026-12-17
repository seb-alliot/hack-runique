// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("tentative"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Alias::new("joueur_id")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("niveau_id")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("saisie")).text().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("suite"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("Suite").into_iden(), variants: vec![Alias::new("Ratee").into_iden(), Alias::new("Reussie").into_iden(), Alias::new("Signalee").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null())
                    .col(ColumnDef::new(Alias::new("cree_le")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tentative_joueur_id_joueur_fkey")
                    .from(Alias::new("tentative"), Alias::new("joueur_id"))
                    .to(Alias::new("joueur"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tentative_niveau_id_niveau_fkey")
                    .from(Alias::new("tentative"), Alias::new("niveau_id"))
                    .to(Alias::new("niveau"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tentative_joueur_id")
                    .table(Alias::new("tentative"))
                    .col(Alias::new("joueur_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tentative_niveau_id")
                    .table(Alias::new("tentative"))
                    .col(Alias::new("niveau_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tentative"))
                    .name("tentative_joueur_id_joueur_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tentative"))
                    .name("tentative_niveau_id_niveau_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tentative_joueur_id").table(Alias::new("tentative")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tentative_niveau_id").table(Alias::new("tentative")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tentative"))
                .to_owned())
            .await?;
        Ok(())
}
}
