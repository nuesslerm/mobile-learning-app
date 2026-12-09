use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

/// The table keeps the upper-case names of the layout it replaces, so `wf ci db query` reads what it always read.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "WF_USAGE")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false, column_name = "KEY")]
    pub key: String,
    #[sea_orm(column_name = "TS")]
    pub ts: i64,
    #[sea_orm(column_name = "COMMAND")]
    pub command: Option<String>,
    #[sea_orm(column_name = "EXIT_CODE")]
    pub exit_code: Option<i64>,
    #[sea_orm(column_name = "DURATION_MS")]
    pub duration_ms: Option<i64>,
    #[sea_orm(column_name = "ERROR")]
    pub error: Option<String>,
    #[sea_orm(column_name = "WF_VERSION")]
    pub wf_version: Option<String>,
    #[sea_orm(column_name = "OS")]
    pub os: Option<String>,
    #[sea_orm(column_name = "EXTRA")]
    pub extra: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
