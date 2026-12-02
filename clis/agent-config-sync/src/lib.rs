
mod domain;
mod infrastructure;

pub use infrastructure::help_table::HELP;
pub use infrastructure::verb::COMMANDS;

pub type Res<T> = Result<T, String>;

pub const SOURCES_PATH: &str = ".agents/config/sources.json";
pub const SHARED_SKILLS_DIR: &str = ".agents/skills";

pub use domain::{paths};

pub use infrastructure::{cli, contract, fsx, guard, render, sync, verb};
