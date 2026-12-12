//! `wf content render-mascots`: Blender renders the parts, cwebp packs them, and the layer module the app imports follows the files.
use crate::support::{repo_root, SlotSandbox};
use serde_json::Value;

const MODULE: &str = "frontend/libraries/skin/src/core/mascot/renderedLayers.ts";

fn sandbox() -> SlotSandbox {
    let sandbox = SlotSandbox::new("wf-flow-render-mascots-");
    let script = std::fs::read(repo_root().join("clis/mascot-render/render_mascots.py")).unwrap();
    sandbox.file("clis/mascot-render/render_mascots.py", script);
    sandbox
}

#[test]
fn render_mascots_writes_the_webp_layers_and_the_module_that_imports_them() {
    // Given a Blender that renders a body and a left arm for the asked mascot, and a cwebp that packs a PNG.
    let sandbox = sandbox();
    sandbox.stub("blender", r#"mkdir -p "$7/${10}"; printf body > "$7/${10}/body.png"; printf arm > "$7/${10}/armL.png""#);
    sandbox.stub("cwebp", r#"cp "$6" "$8""#);
    let blender = sandbox.bin_dir.join("blender").display().to_string();

    // When Pip is rendered.
    let run = sandbox.run(&["content", "render-mascots", "--only", "pip"], &[("WF_BLENDER", &blender), ("WF_USAGE", "off")]);

    // Then its layers are on disk and the module imports each one under its layer name.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let reply: Value = serde_json::from_str(run.stdout.trim()).unwrap();
    assert_eq!((reply["rendered"][0].as_str(), reply["layers"].as_u64()), (Some("pip"), Some(2)));
    let layer = sandbox.repo.join("frontend/libraries/skin/assets/mascots/rendered/pip/armL.webp");
    assert_eq!(std::fs::read(layer).unwrap(), b"arm");
    let module = std::fs::read_to_string(sandbox.repo.join(MODULE)).unwrap();
    assert!(module.contains("import pip_armL from '../../../assets/mascots/rendered/pip/armL.webp';"), "{module}");
    assert!(module.contains("pip: { 'armL': pip_armL, 'body': pip_body },"), "{module}");

    // And a check against those files passes, until a layer appears that the module does not import.
    let check = sandbox.run(&["content", "render-mascots", "--check"], &[("WF_USAGE", "off")]);
    assert_eq!(check.exit_code, 0, "{}{}", check.stdout, check.stderr);
    sandbox.file("frontend/libraries/skin/assets/mascots/rendered/pip/legL.webp", "leg");
    let stale = sandbox.run(&["content", "render-mascots", "--check"], &[("WF_USAGE", "off")]);
    assert_eq!(stale.exit_code, 1, "{}{}", stale.stdout, stale.stderr);
    assert!(stale.stdout.contains("renderedLayers.ts differs"), "{}", stale.stdout);
}
