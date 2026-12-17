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
                    .table(Alias::new("signalement"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Alias::new("joueur_id")).integer().null())
                    .col(ColumnDef::new(Alias::new("techno")).string_len(60).not_null())
                    .col(ColumnDef::new(Alias::new("recit")).text().not_null())
                    .col(ColumnDef::new(Alias::new("cree_le")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("signalement_joueur_id_joueur_fkey")
                    .from(Alias::new("signalement"), Alias::new("joueur_id"))
                    .to(Alias::new("joueur"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_signalement_joueur_id")
                    .table(Alias::new("signalement"))
                    .col(Alias::new("joueur_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("signalement"))
                    .name("signalement_joueur_id_joueur_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_signalement_joueur_id").table(Alias::new("signalement")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("signalement"))
                .to_owned())
            .await?;
        Ok(())
}
}
