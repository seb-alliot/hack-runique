// runique: from none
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
                    .foreign_key(
                        ForeignKey::create()
                            .name("partie_joueur_id_joueur_fkey")
                            .from(Alias::new("partie"), Alias::new("joueur_id"))
                            .to(Alias::new("joueur"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction)
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("partie_niveau_id_niveau_fkey")
                            .from(Alias::new("partie"), Alias::new("niveau_id"))
                            .to(Alias::new("niveau"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction)
                    )
                    .to_owned()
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

        {
            let backs_fk = manager.get_connection().get_database_backend() == sea_orm::DbBackend::MySql
                && manager
                    .get_connection()
                    .query_one(
                        &Query::select()
                            .expr(Expr::val(1))
                            .from((Alias::new("information_schema"), Alias::new("KEY_COLUMN_USAGE")))
                            .and_where(Expr::col(Alias::new("TABLE_SCHEMA")).eq(Expr::cust("DATABASE()")))
                            .and_where(Expr::col(Alias::new("TABLE_NAME")).eq("partie"))
                            .and_where(Expr::col(Alias::new("COLUMN_NAME")).eq("niveau_id"))
                            .and_where(Expr::col(Alias::new("REFERENCED_TABLE_NAME")).is_not_null())
                            .to_owned(),
                    )
                    .await?
                    .is_some();
            if !backs_fk {
                manager
                    .create_index(
                        Index::create()
                            .name("idx_partie_niveau_id")
                            .table(Alias::new("partie"))
                            .col(Alias::new("niveau_id"))
                            .to_owned(),
                    )
                    .await?;
            }
        }

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop()
                .table(Alias::new("partie"))
                .to_owned())
            .await?;
        Ok(())
}
}
