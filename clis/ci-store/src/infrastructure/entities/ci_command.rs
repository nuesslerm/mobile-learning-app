use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "CI_COMMAND")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub run_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub job: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub step_no: i64,
    #[sea_orm(primary_key, auto_increment = false)]
    pub seq: i64,
    pub parent_step: String,
    pub command: String,
    pub category: String,
    pub subcategory: String,
    pub source: String,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub duration_ms: i64,
    pub outcome: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
