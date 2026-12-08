use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_RESOURCES")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub perf_run_id: String,
    pub guest_ram_mb: Option<i64>,
    pub cores: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub cpu_p95: Option<f64>,
    pub cpu_max: Option<f64>,
    pub cpu_seconds: Option<f64>,
    pub mem_avg_mb: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub swap_peak_mb: Option<f64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
