use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_REGRESSION")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub perf_run_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub metric: String,
    pub baseline_perf_run_id: String,
    pub baseline: f64,
    pub value: f64,
    pub delta_pct: f64,
    pub verdict: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
