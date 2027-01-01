//! `wf design refresh`: a file that uses the library, brought to the library's published version. It writes the program
//! that swaps the file's instances, or only says which ones are behind.
use super::Wiring;
use crate::application::draw::RefreshInstances;
use crate::application::ports::{Place, Sources};
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SPEC: Spec = Spec { values: &["out"], flags: &["check"], positional: Positional::None, ..Spec::NONE };

pub(super) fn refresh(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let Some(out) = p.val("out") else {
        return Err(failed("want --out <file>", "wf design refresh --out <file> [--check]"));
    };
    wired.design(Place::default(), Sources::default()).run(RefreshInstances { check: p.flag("check"), out: Path::new(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wf_kit::args::parse_spec;

    /// The script the verb writes with `args`.
    fn script(dir: &Path, args: &[&str]) -> String {
        let file = dir.join("refresh.js");
        let args: Vec<String> = ["--out", file.to_str().unwrap()].iter().chain(args).map(|s| s.to_string()).collect();
        refresh(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
        std::fs::read_to_string(&file).unwrap()
    }

    #[test]
    fn given_a_file_with_an_instance_older_than_its_published_component_when_it_is_checked_and_refreshed_then_only_that_one_is_swapped_and_the_rest_is_reported() {
        // Given a file that placed a Card twice, a Chip and a Badge of the library, and an instance of its own
        let file = r#"
            const paint = (r) => [{ type: 'SOLID', color: { r, g: 0, b: 0 } }];
            const component = (name, r) => Object.assign(figma.createComponent(), { name, fills: paint(r) });
            canvas.publish('card', component('State=default', 1), 'Card');
            canvas.publish('chip', component('Chip', 1));
            canvas.publish('badge', component('Badge', 1));
            const [home, more] = ['Home', 'More'].map((name) => Object.assign(figma.createPage(), { name }));
            const placed = async (key, to, name) => { const made = (await figma.importComponentByKeyAsync(key)).createInstance(); Object.assign(made, { name, x: 40 }); to.appendChild(made); return made; };
            const frame = figma.createFrame(); home.appendChild(frame);
            await placed('card', frame, 'First card');
            await placed('chip', home, 'A chip');
            await placed('card', more, 'Second card');
            await placed('badge', more, 'A badge');
            more.appendChild(Object.assign(component('Own', 1).createInstance(), { name: 'Own' }));
        "#;
        // And a library that published the Card anew since, and a Badge that can no longer be imported
        let published = "canvas.publish('card', component('State=default', 0.5), 'Card'); canvas.withdraw('badge');";

        // When the file is checked, refreshed, and refreshed again
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();
        let (check, swap) = (script(dir.path(), &["--check"]), script(dir.path(), &[]));
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.path().join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{file}\n{published}\nconst check = async () => {{ {check} }}; const swap = async () => {{ {swap} }};\nconst checked = await check(); const before = canvas.pages(); const first = await swap(); const second = await swap();\nconsole.log(JSON.stringify([checked, before, first, second, canvas.pages()]));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let ran = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((ran.code, ran.timed_out), (0, false), "{}", ran.stderr);
        let ran: Value = serde_json::from_str(&ran.stdout).unwrap();
        let (checked, before, first, second, after) = (&ran[0], &ran[1], &ran[2], &ran[3], &ran[4]);

        // Then the check names both old cards with their page and component, and changed neither
        let named = |list: &Value| list.as_array().unwrap().iter().map(|one| json!([one["page"], one["name"], one["component"]])).collect::<Vec<_>>();
        let red = |card: &Value| card["fills"][0]["color"]["r"].as_f64();
        assert_eq!(named(&checked["old"]), [json!(["Home", "First card", "Card · State=default"]), json!(["More", "Second card", "Card · State=default"])], "{checked}");
        assert_eq!((&checked["instances"], &checked["components"], &checked["swapped"], red(&before[0]["children"][0]["children"][0])), (&json!(4), &json!(3), &json!({}), Some(1.0)));
        // And the refresh swapped both, where they stood and under their names, and left none behind
        assert_eq!((&first["swapped"], &first["old"]), (&json!({ "Card · State=default": 2 }), &json!([])), "{first}");
        let card = &after[0]["children"][0]["children"][0];
        assert_eq!((red(card), &card["name"], &card["x"]), (Some(0.5), &json!("First card"), &json!(40)));
        // And the chip, which was current, stayed as it was
        assert_eq!(after[0]["children"][1], before[0]["children"][1]);
        // And the badge that cannot be imported is reported with the reason
        assert_eq!(named(&first["unavailable"]), [json!(["More", "A badge", "Badge"])]);
        assert!(first["unavailable"][0]["why"].as_str().is_some_and(|why| why.contains("not found")), "{first}");
        // And a second refresh finds nothing to do
        assert_eq!((&second["swapped"], &second["old"]), (&json!({}), &json!([])));
    }
}
