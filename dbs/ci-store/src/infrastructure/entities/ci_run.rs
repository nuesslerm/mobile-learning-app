use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "CI_RUN")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub run_id: String,
    pub workflow: Option<String>,
    pub wall_s: Option<f64>,
    pub runner_s: Option<f64>,
    pub peak_jobs: Option<i64>,
    pub avg_jobs: Option<f64>,
    pub queue_s_total: Option<f64>,
    pub queue_s_max: Option<f64>,
    pub jobs: Option<i64>,
    pub critical_path_job: Option<String>,
    pub critical_path_s: Option<f64>,
    pub parallel_efficiency: Option<f64>,
    pub baseline_run_id: Option<String>,
    pub suggestion: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
