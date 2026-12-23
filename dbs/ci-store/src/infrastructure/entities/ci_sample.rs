use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "CI_SAMPLE")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub run_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub job: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub t: i64,
    pub cpu: f64,
    pub mem_used_mb: f64,
    pub mem_total_mb: Option<f64>,
    pub iowait_pct: Option<f64>,
    pub load1: Option<f64>,
    pub swap_used_mb: Option<f64>,
    pub psi_cpu: Option<f64>,
    pub psi_mem: Option<f64>,
    pub psi_io: Option<f64>,
    pub procs_running: Option<i64>,
    pub read_kb: Option<i64>,
    pub write_kb: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
