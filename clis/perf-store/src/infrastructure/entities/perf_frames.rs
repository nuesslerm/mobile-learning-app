use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_FRAMES")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub perf_run_id: String,
    pub frames: i64,
    pub janky_frames: i64,
    pub janky_pct: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub loop_growth_bytes: Option<i64>,
    pub metrics_json: String,
    pub memory_json: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
