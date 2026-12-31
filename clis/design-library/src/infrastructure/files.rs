//! The files both adapters read and write: pictures as PNG, answers as JSON, programs as text.
use crate::application::{failed, Failure};
use harness_core::golden::{self, Image};
use serde_json::Value;
use std::path::Path;

pub(crate) fn picture(path: &Path, next: &'static str) -> Result<Image, Failure> {
    let bytes = std::fs::read(path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), next))?;
    golden::decode(&bytes).map_err(|e| failed(format!("{} is not a PNG: {e}", path.display()), next))
}

pub(crate) fn keep(image: &Image, path: &Path) -> Result<(), Failure> {
    let write = golden::encode(image).and_then(|bytes| write(path, &bytes).map_err(|e| e.to_string()));
    write.map_err(|e| failed(format!("cannot write {}: {e}", path.display()), "give --out a directory that can be written"))
}

/// What a file holds as JSON: `unread` is what to do when it cannot be read, `unlike` when it is not JSON.
pub(crate) fn json(path: &Path, unread: &'static str, unlike: &'static str) -> Result<Value, Failure> {
    let text = std::fs::read_to_string(path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), unread))?;
    serde_json::from_str(&text).map_err(|e| failed(format!("{} is not JSON: {e}", path.display()), unlike))
}

/// A file with the folders above it made first.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, bytes))
}
