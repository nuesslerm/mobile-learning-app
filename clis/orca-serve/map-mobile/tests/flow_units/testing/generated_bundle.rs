use orca_map_mobile::testing::Recorded;
use sha2::{Digest, Sha256};

fn hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn given_the_recorded_manifest_when_the_bundle_is_generated_then_every_file_has_the_size_and_hash_the_reference_computed() {
    // Given the manifest the pinned reference built for the recorded files
    let recorded = Recorded::load();
    let manifest = recorded.manifest_result()["manifest"].clone();
    // When the files are generated from their recorded generators
    let dir = recorded.bundle();
    // Then each is the size and sha256 of the asset the reference listed, and the sizes add up to its total
    let mut total = 0;
    for asset in manifest["assets"].as_array().unwrap() {
        let bytes = std::fs::read(dir.path().join(asset["path"].as_str().unwrap())).unwrap();
        assert_eq!(bytes.len() as u64, asset["byteLength"].as_u64().unwrap(), "{asset}");
        assert_eq!(hex(&bytes), asset["sha256"].as_str().unwrap(), "{asset}");
        total += bytes.len() as u64;
    }
    assert_eq!(total, manifest["totalBytes"].as_u64().unwrap());
}

#[test]
fn given_the_recorded_windows_when_the_generated_files_are_cut_then_each_window_has_the_hash_and_length_the_reference_gave() {
    // Given the windows the reference served, one per grid step of each asset
    let recorded = Recorded::load();
    let dir = recorded.bundle();
    let grid = recorded.goldens()["chunkBytes"].as_u64().unwrap() as usize;
    for w in recorded.windows() {
        // When the same window is cut from the generated file
        let bytes = std::fs::read(dir.path().join(w["path"].as_str().unwrap())).unwrap();
        let from = (w["offset"].as_u64().unwrap() as usize).min(bytes.len());
        let piece = &bytes[from..(from + grid).min(bytes.len())];
        // Then its length and hash are the recorded ones
        assert_eq!((piece.len() as u64, hex(piece)), (w["windowLength"].as_u64().unwrap(), w["windowSha256"].as_str().unwrap().to_string()), "{w}");
    }
}
