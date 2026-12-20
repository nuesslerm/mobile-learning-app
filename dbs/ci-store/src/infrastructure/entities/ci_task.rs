use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "CI_TASK")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub run_id: String,
    #[sea_orm(primary_key, auto_increment = false, default_value = "")]
    pub area: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub task: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub hash: String,
    pub sha: String,
    pub ts: i64,
    pub job: String,
    pub outcome: String,
    pub ms: i64,
    pub passed: i64,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub cpu_s: Option<f64>,
    pub workflow: Option<String>,
    pub gh_job: Option<String>,
    pub cache_stage: Option<String>,
    pub attempt: Option<String>,
    pub restored_key: Option<String>,
    pub dir_has_hash: Option<i64>,
    pub db_has_hash: Option<i64>,
    pub miss_reason: Option<String>,
    pub miss_detail: Option<String>,
    pub cores_used: Option<f64>,
    pub concurrent: Option<i64>,
    pub cpu_avg: Option<f64>,
    pub mem_peak_mb: Option<f64>,
    pub shard: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
