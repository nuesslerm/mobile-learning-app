use sea_orm::entity::prelude::{ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation, EntityTrait, EnumIter, PrimaryKeyTrait};

/// The table keeps the upper-case names of the layout it replaces, so `wf ci db query` reads what it always read.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "TEST_RESULTS")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false, column_name = "KEY")]
    pub key: String,
    #[sea_orm(column_name = "TS")]
    pub ts: i64,
    #[sea_orm(column_name = "RUN_ID")]
    pub run_id: Option<String>,
    #[sea_orm(column_name = "HARNESS")]
    pub harness: Option<String>,
    #[sea_orm(column_name = "SUITE_OR_RUNBOOK")]
    pub suite_or_runbook: Option<String>,
    #[sea_orm(column_name = "JOB_ID")]
    pub job_id: Option<String>,
    #[sea_orm(column_name = "SHA")]
    pub sha: Option<String>,
    #[sea_orm(column_name = "METRO_COMMIT")]
    pub metro_commit: Option<String>,
    #[sea_orm(column_name = "VERDICT")]
    pub verdict: Option<String>,
    #[sea_orm(column_name = "EXIT_CODE")]
    pub exit_code: Option<i64>,
    #[sea_orm(column_name = "DURATION_S")]
    pub duration_s: Option<f64>,
    #[sea_orm(column_name = "ATTEMPT")]
    pub attempt: Option<i64>,
    #[sea_orm(column_name = "RETRY_REASON")]
    pub retry_reason: Option<String>,
    #[sea_orm(column_name = "DEVICE_OR_SCREEN")]
    pub device_or_screen: Option<String>,
    #[sea_orm(column_name = "PLATFORM")]
    pub platform: Option<String>,
    #[sea_orm(column_name = "RAN_ON")]
    pub ran_on: Option<String>,
    #[sea_orm(column_name = "STEPS")]
    pub steps: Option<i64>,
    #[sea_orm(column_name = "SCREENSHOTS")]
    pub screenshots: Option<i64>,
    #[sea_orm(column_name = "RECORDINGS")]
    pub recordings: Option<i64>,
    #[sea_orm(column_name = "GOLDENS_TOTAL")]
    pub goldens_total: Option<i64>,
    #[sea_orm(column_name = "GOLDENS_FAILED")]
    pub goldens_failed: Option<i64>,
    #[sea_orm(column_name = "WARNINGS")]
    pub warnings: Option<i64>,
    #[sea_orm(column_name = "DEBUG_HITS")]
    pub debug_hits: Option<i64>,
    #[sea_orm(column_name = "TESTS_TOTAL")]
    pub tests_total: Option<i64>,
    #[sea_orm(column_name = "TESTS_FAILED")]
    pub tests_failed: Option<i64>,
    #[sea_orm(column_name = "REPORT_PATH")]
    pub report_path: Option<String>,
    #[sea_orm(column_name = "TIMING_JSON")]
    pub timing_json: Option<String>,
    #[sea_orm(column_name = "NOTE")]
    pub note: Option<String>,
    #[sea_orm(column_name = "EXTRA")]
    pub extra: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
