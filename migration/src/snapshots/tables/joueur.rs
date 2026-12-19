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
                    .table(Alias::new("joueur"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Alias::new("compte_id")).integer().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("pseudo")).string_len(30).not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("au_classement")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("chrono")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("cree_le")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("derniere_connexion")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("joueur_compte_id_eihwaz_users_fkey")
                    .from(Alias::new("joueur"), Alias::new("compte_id"))
                    .to(Alias::new("eihwaz_users"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("joueur"))
                    .name("joueur_compte_id_eihwaz_users_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("joueur"))
                .to_owned())
            .await?;
        Ok(())
}
}
