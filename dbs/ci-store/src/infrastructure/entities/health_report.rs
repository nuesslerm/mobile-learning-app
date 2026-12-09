use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

/// The table keeps the upper-case names of the layout it replaces, so `wf ci db query` reads what it always read.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "HEALTH_REPORTS")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false, column_name = "KEY")]
    pub key: String,
    #[sea_orm(column_name = "TS")]
    pub ts: i64,
    #[sea_orm(column_name = "ROW")]
    pub row: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
