use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_RUN")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub ci_run_id: String,
    pub job: String,
    pub journey: String,
    pub platform: String,
    pub device: String,
    pub skin: Option<String>,
    pub app_sha: String,
    pub boot_ms: Option<i64>,
    pub outcome: String,
    pub recorded_at: i64,
    pub journey_version: i64,
    pub source: String,
    pub profile: String,
    pub build_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
