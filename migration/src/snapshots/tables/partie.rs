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
                    .table(Alias::new("partie"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Alias::new("joueur_id")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("niveau_id")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("commencee_le")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("reussie_le")).date_time().null())
                    .col(ColumnDef::new(Alias::new("duree")).integer().null())
                    .col(ColumnDef::new(Alias::new("essais")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("attaque")).text().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("partie_joueur_id_joueur_fkey")
                    .from(Alias::new("partie"), Alias::new("joueur_id"))
                    .to(Alias::new("joueur"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("partie_niveau_id_niveau_fkey")
                    .from(Alias::new("partie"), Alias::new("niveau_id"))
                    .to(Alias::new("niveau"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("partie_joueur_id_niveau_id_uniq")
                    .table(Alias::new("partie"))
                    .col(Alias::new("joueur_id"))
                    .col(Alias::new("niveau_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_partie_niveau_id")
                    .table(Alias::new("partie"))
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
                    .table(Alias::new("partie"))
                    .name("partie_joueur_id_joueur_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("partie"))
                    .name("partie_niveau_id_niveau_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("partie_joueur_id_niveau_id_uniq").table(Alias::new("partie")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_partie_niveau_id").table(Alias::new("partie")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("partie"))
                .to_owned())
            .await?;
        Ok(())
}
}
