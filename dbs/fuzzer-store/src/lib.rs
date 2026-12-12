pub mod application;
pub mod domain;
mod infrastructure;

pub async fn open(path: &std::path::Path) -> Result<Box<dyn application::FuzzerStore>, String> {
    Ok(Box::new(
        infrastructure::SqliteFuzzerStore::open(path).await?,
    ))
}
