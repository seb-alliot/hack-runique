// runique: from m20261217_141526_create_joueur_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("joueur"))
                    .add_column(ColumnDef::new(Alias::new("derniere_connexion")).date_time().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("joueur"))
                    .drop_column(Alias::new("derniere_connexion"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
