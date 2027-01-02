//! One adapter per technology behind `BlobStore` and `BlobAdmin`.

pub mod azure_cli;
pub mod azure_store;
pub mod dir;
pub mod http;
pub mod par;
pub mod sigv4;

pub use azure_cli::AzureCli;
pub use azure_store::AzureStore;
pub use dir::DirStore;
pub use http::{Auth, HttpStore, S3Location, Side};
pub use par::OciParStore;
pub mod cache;
pub mod target_server;
pub mod compile_server;
pub mod stores;
