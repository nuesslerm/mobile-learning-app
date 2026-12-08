use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_SPAN")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub perf_run_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub span_id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub start_ms: i64,
    pub duration_ms: i64,
    pub attrs_json: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
