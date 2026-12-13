use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "CI_JOB")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub run_id: String,
    #[sea_orm(primary_key, auto_increment = false, default_value = "")]
    pub area: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub job: String,
    pub sha: String,
    pub ts: i64,
    pub kind: String,
    pub secs: i64,
    pub queued: i64,
    pub conclusion: Option<String>,
    pub started: Option<i64>,
    pub group_key: Option<String>,
    pub step: Option<String>,
    pub excerpt: Option<String>,
    pub queued_s: Option<i64>,
    pub runner: Option<String>,
    pub workflow: Option<String>,
    pub cores: Option<i64>,
    pub samples: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub cpu_p95: Option<f64>,
    pub cpu_max: Option<f64>,
    pub iowait_avg: Option<f64>,
    pub mem_avg_mb: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub swap_peak_mb: Option<f64>,
    pub load1_max: Option<f64>,
    pub psi_cpu_max: Option<f64>,
    pub psi_mem_max: Option<f64>,
    pub psi_io_max: Option<f64>,
    pub read_mb: Option<f64>,
    pub write_mb: Option<f64>,
    pub duration_s: Option<f64>,
    pub idle_s: Option<f64>,
    pub saturated_s: Option<f64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
