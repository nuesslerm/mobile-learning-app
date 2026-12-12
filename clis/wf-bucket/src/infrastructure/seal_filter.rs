//! The git clean/smudge filter that keeps the local measurement database plain in the working tree and sealed in git.
//! The seal is XChaCha20-Poly1305 under `CI_DB_KEY` over the zlib-packed file, with the nonce derived from the key and the content:
//! the same database always seals to the same bytes, so an unchanged file never shows as modified.
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

pub const MAGIC: &[u8] = b"WFSEAL1\n";
pub const FILTER: &str = "wfseal";
/// What the filter runs by default: this checkout's own `wf`, built on demand (git runs a filter from the top of the working tree), so no installed `wf` has to know the command.
pub const IN_REPO_WF: &str = "cargo run -q --locked --manifest-path clis/Cargo.toml -p wf-lazy --";
/// GitHub refuses a file over 100 MB; the filter stops a commit well before that.
pub const MAX_SEALED_BYTES: usize = 90 * 1024 * 1024;

pub fn ensure_fits(sealed: usize, limit: usize) -> Result<(), String> {
    if sealed <= limit {
        return Ok(());
    }
    Err(format!("the sealed database is {} MB, over the {} MB git limit: run `wf test run --performance --prune` to roll old spans up first", sealed >> 20, limit >> 20))
}

fn nonce(key: &[u8; 32], plain: &[u8]) -> [u8; 24] {
    let digest = Sha256::new().chain_update(b"wfseal-nonce\0").chain_update(key).chain_update(plain).finalize();
    digest[..24].try_into().expect("a sha-256 digest holds 24 bytes")
}

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Git's clean step: a plain database becomes its sealed form. Bytes that are already sealed (a checkout made without the key) stay as they are.
pub fn clean(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>, String> {
    if is_sealed(bytes) {
        return Ok(bytes.to_vec());
    }
    let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    packer.write_all(bytes).map_err(|e| e.to_string())?;
    let packed = packer.finish().map_err(|e| e.to_string())?;
    let nonce = nonce(key, bytes);
    let sealed = XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&nonce), packed.as_slice()).map_err(|_| "sealing failed".to_string())?;
    ensure_fits(MAGIC.len() + nonce.len() + sealed.len(), MAX_SEALED_BYTES)?;
    Ok([MAGIC, &nonce, &sealed].concat())
}

/// Git's smudge step: sealed bytes become the plain database. Plain bytes pass through, and so does a sealed file when there is no key
/// or the key does not open it, with the reason returned so the caller can warn: a checkout must never fail for want of the key.
pub fn smudge(key: Option<&[u8; 32]>, bytes: &[u8]) -> (Vec<u8>, Option<String>) {
    let Some(body) = bytes.strip_prefix(MAGIC) else { return (bytes.to_vec(), None) };
    let Some(key) = key else { return (bytes.to_vec(), Some("no key: the database stays sealed in the working tree".into())) };
    if body.len() < 24 {
        return (bytes.to_vec(), Some("the sealed file is cut short".into()));
    }
    let (nonce, sealed) = body.split_at(24);
    let Ok(packed) = XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce), sealed) else {
        return (bytes.to_vec(), Some("the key does not open the sealed file".into()));
    };
    let mut plain = Vec::new();
    match flate2::read::ZlibDecoder::new(packed.as_slice()).read_to_end(&mut plain) {
        Ok(_) => (plain, None),
        Err(e) => (bytes.to_vec(), Some(format!("the sealed file does not unpack ({e})"))),
    }
}

/// Registers the filter in this repository's git config and routes `path` through it in `.gitattributes`.
/// `required` makes git stop a commit when the clean step fails, so a missing key can never commit the plain database.
pub fn install(root: &Path, wf: &str, path: &str) -> Result<(), String> {
    let git = |args: &[&str]| -> Result<(), String> {
        let status = waits::status(Command::new("git").arg("-C").arg(root).args(args), std::time::Duration::from_secs(300)).map_err(|e| e.to_string())?;
        status.success().then_some(()).ok_or_else(|| format!("git {} failed", args.join(" ")))
    };
    git(&["config", &format!("filter.{FILTER}.clean"), &format!("{wf} perf seal clean")])?;
    git(&["config", &format!("filter.{FILTER}.smudge"), &format!("{wf} perf seal smudge")])?;
    git(&["config", &format!("filter.{FILTER}.required"), "true"])?;
    let attributes = root.join(".gitattributes");
    let line = format!("{path} filter={FILTER} -diff");
    let current = std::fs::read_to_string(&attributes).unwrap_or_default();
    if !current.lines().any(|l| l.trim() == line) {
        let separator = if current.is_empty() || current.ends_with('\n') { "" } else { "\n" };
        std::fs::write(&attributes, format!("{current}{separator}{line}\n")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7; 32];

    #[test]
    fn given_a_database_when_cleaned_twice_then_the_sealed_bytes_are_identical_and_smudge_restores_it() {
        let plain = b"SQLite format 3\0 rows rows rows".repeat(50);
        let first = clean(&KEY, &plain).unwrap();
        assert_eq!(first, clean(&KEY, &plain).unwrap());
        assert!(is_sealed(&first) && first.len() < plain.len());
        assert_eq!(smudge(Some(&KEY), &first), (plain, None));
    }

    #[test]
    fn given_a_sealed_size_over_the_limit_when_checked_then_the_commit_is_refused_with_the_way_out() {
        assert!(ensure_fits(10, 10).is_ok());
        let refused = ensure_fits(11 << 20, 10 << 20).unwrap_err();
        assert!(refused.contains("11 MB") && refused.contains("--prune"));
    }

    #[test]
    fn given_a_sealed_checkout_when_cleaned_again_then_it_is_not_sealed_twice() {
        let sealed = clean(&KEY, b"rows").unwrap();
        assert_eq!(clean(&KEY, &sealed).unwrap(), sealed);
    }

    #[test]
    fn given_no_key_or_another_key_when_smudged_then_the_sealed_bytes_pass_through_with_a_reason() {
        let sealed = clean(&KEY, b"rows").unwrap();
        let (kept, reason) = smudge(None, &sealed);
        assert_eq!((kept.as_slice(), reason.is_some()), (sealed.as_slice(), true));
        let (kept, reason) = smudge(Some(&[9; 32]), &sealed);
        assert_eq!((kept.as_slice(), reason.is_some()), (sealed.as_slice(), true));
        assert_eq!(smudge(Some(&KEY), b"plain"), (b"plain".to_vec(), None));
    }
}
