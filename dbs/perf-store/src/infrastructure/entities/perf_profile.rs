use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "PERF_PROFILE")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub perf_run_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub screen: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub interaction: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub component: String,
    pub commits: i64,
    pub renders: i64,
    pub actual_ms: Option<f64>,
    pub max_commits: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
