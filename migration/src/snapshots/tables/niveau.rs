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
                    .table(Alias::new("niveau"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).integer().not_null().auto_increment().primary_key())
                    .col(ColumnDef::new(Alias::new("theme")).string_len(30).not_null())
                    .col(ColumnDef::new(Alias::new("numero")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("titre")).string_len(120).not_null())
                    .col(ColumnDef::new(Alias::new("enonce")).text().not_null())
                    .col(ColumnDef::new(Alias::new("indice")).text().not_null())
                    .col(ColumnDef::new(Alias::new("points")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("runique")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ouvert")).boolean().not_null().default(true))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("niveau_theme_numero_uniq")
                    .table(Alias::new("niveau"))
                    .col(Alias::new("theme"))
                    .col(Alias::new("numero"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("niveau_theme_numero_uniq").table(Alias::new("niveau")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("niveau"))
                .to_owned())
            .await?;
        Ok(())
}
}
