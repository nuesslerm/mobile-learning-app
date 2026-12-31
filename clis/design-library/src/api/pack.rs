//! `wf design pack`: scripts written earlier as one upload, and the short scripts that run them from the canvas.
use super::Wiring;
use crate::application::pack::PackPrograms;
use crate::application::ports::{Place, Sources};
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SPEC: Spec = Spec { values: &["out"], positional: Positional::Any, ..Spec::NONE };

pub(super) fn pack(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(out), false) = (p.val("out"), p.positional.is_empty()) else {
        return Err(failed("want the scripts to pack and --out <dir>", "wf design pack <script>... --out <dir>"));
    };
    let programs: Vec<&Path> = p.positional.iter().map(Path::new).collect();
    wired.design(Place::default(), Sources::default()).run(PackPrograms { programs: &programs, out: Path::new(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wf_kit::args::parse_spec;

    /// What Figma makes of an uploaded SVG, as observed: a text layer an element, named by its id, holding its text.
    const UPLOADED: &str = r#"
        const upload = (svg) => {
            const page = canvas.figma.root.children.find((one) => one.name === '.transport');
            for (const [, name, text] of svg.matchAll(/<text id="([^"]+)"[^>]*>([^<]*)<\/text>/g)) {
                const layer = canvas.figma.createText(); layer.name = name; layer.characters = text.replace(/\s+/g, ' '); page.appendChild(layer);
            }
        };
    "#;

    #[test]
    fn given_two_scripts_when_they_are_packed_uploaded_and_run_from_the_canvas_then_each_does_what_it_did_and_a_script_that_was_not_uploaded_is_refused() {
        // Given two scripts: one names a page in text an SVG cannot hold as it is, one answers what the first left
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (first, second) = (dir.join("draw.js"), dir.join("read.js"));
        std::fs::write(&first, "const page = figma.createPage();\npage.name = 'Compare · Dark <&> 100%  wide';\nreturn { made: page.name };\n").unwrap();
        std::fs::write(&second, "return { pages: figma.root.children.map((page) => page.name) };\n").unwrap();
        let packed_to = |out: &str, scripts: &[&Path]| {
            let args: Vec<String> = scripts.iter().map(|one| one.display().to_string()).chain(["--out".to_string(), dir.join(out).display().to_string()]).collect();
            super::pack(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap()
        };

        // When they are packed, the package is uploaded and the short scripts run in their order
        let wrote = packed_to("packed", &[&first, &second]);
        // And the first script is changed and packed again, but its package is not uploaded
        std::fs::write(&first, "return { made: 'another' };\n").unwrap();
        let stale = packed_to("stale", &[&first]);
        let read = |file: &Value| std::fs::read_to_string(file.as_str().unwrap()).unwrap();
        let step = |script: String| format!("await (async () => {{ {script} }})()");
        let program = dir.join("run.mjs");
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        std::fs::write(
            &program,
            format!(
                "{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\ncanvas.figma.createPage().name = 'Cover';\n{UPLOADED}\nconst opened = {};\nupload({});\nconst ran = [{}, {}];\nconst refused = await (async () => {{ {} }})().catch((e) => e.message);\nconst closed = {};\nprocess.stdout.write(JSON.stringify({{ opened, ran, refused, closed, pages: canvas.figma.root.children.map((page) => page.name) }}));\n",
                step(read(&wrote["open"])),
                json!(read(&wrote["package"])),
                step(read(&wrote["runs"][0]["script"])),
                step(read(&wrote["runs"][1]["script"])),
                read(&stale["runs"][0]["script"]),
                step(read(&wrote["close"])),
            ),
        )
        .unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let out = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        let package = read(&wrote["package"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((out.code, out.timed_out), (0, false), "{}", out.stderr);
        let ran: Value = serde_json::from_str(&out.stdout).unwrap();

        // Then the verb names the upload and a short script a script, in their order
        assert_eq!((&wrote["type"], &wrote["bytes"], wrote["runs"].as_array().map(Vec::len)), (&json!("image/svg+xml"), &json!(package.len()), Some(2)), "{wrote}");
        assert!(wrote["runs"][0]["script"].as_str().unwrap().ends_with("01-draw.js") && wrote["runs"][1]["script"].as_str().unwrap().ends_with("02-read.js"), "{wrote}");
        assert!(wrote["runs"][0]["chars"].as_u64().unwrap() < 3000, "a run script is long: {wrote}");
        // And each script did on the canvas what it does when run as written, its text unharmed by the way it took
        assert_eq!(ran["ran"], json!([{ "made": "Compare · Dark <&> 100%  wide" }, { "pages": ["Cover", ".transport", "Compare · Dark <&> 100%  wide"] }]), "{ran}");
        // And the script whose package was not uploaded is refused, the page gone in the end
        assert_eq!(ran["refused"], json!("the page .transport holds another 01-draw: upload this package"), "{ran}");
        assert_eq!((&ran["closed"], &ran["pages"]), (&json!({ "closed": true }), &json!(["Cover", "Compare · Dark <&> 100%  wide"])), "{ran}");
    }

    #[test]
    fn given_no_script_when_a_package_is_asked_then_it_fails_with_what_is_wanted() {
        // Given only a directory to pack to
        let args = vec!["--out".to_string(), "packed".to_string()];

        // When the package is asked
        let failure = super::pack(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).err().unwrap();

        // Then it says what it wants
        assert_eq!((failure.error.as_str(), failure.next), ("want the scripts to pack and --out <dir>", "wf design pack <script>... --out <dir>"));
    }
}
