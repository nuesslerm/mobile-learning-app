//! The one HTTP client of the CLIs: blocking `ureq`, with the proxy, redirect and timeout choices the call sites used to give `curl`.
//! A transport failure (nothing listening, a timeout, a bad certificate) is an `Err`; any HTTP status, error statuses included, is a
//! `Response`, so a caller decides what a 404 means.


mod infrastructure;

pub use infrastructure::client::{Request, Response, Via, answers, decode_uri_component, download, encode_uri_component, fetch_local, form_encode, put_file};
