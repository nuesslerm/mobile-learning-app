//! One adapter per technology behind `BlobStore` and `BlobAdmin`.

pub mod azure_cli;
pub mod azure_store;
pub mod dir;
pub mod http;
pub mod oci_cli;
pub mod par;
pub mod sigv4;
pub mod tar;

pub use azure_cli::AzureCli;
pub use azure_store::AzureStore;
pub use dir::DirStore;
pub use http::{Auth, HttpStore, S3Location, Side};
pub use oci_cli::{OciCli, OciTenancy};
pub use par::OciParStore;
pub use tar::TarGz;
pub mod app_build;
pub mod cache;
pub mod nx_server;
pub mod pnpm;
pub mod sccache_server;
pub mod storage_guard;
pub mod stores;
