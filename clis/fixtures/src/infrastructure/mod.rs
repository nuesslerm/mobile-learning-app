mod client;
pub mod help_table;
mod lua;
mod media;
mod service;

pub use lua::install;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

fn private(path: &Path, value: &Value) -> Result<(), String> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("no directory")?)
        .map_err(|e| e.to_string())?;
    file.write_all(value.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn execute(args: &[&str]) -> Result<Value, String> {
    match args {
        ["serve"] => service::serve(&client::root()?),
        ["create"] => client::create(3600),
        ["create", ttl] => client::create(
            ttl.parse()
                .map_err(|_| "expected session lifetime in seconds")?,
        ),
        ["launch"] => client::launch(),
        ["report"] => client::report(),
        ["end"] => client::end(),
        ["shutdown"] => client::owner("shutdown", json!({})),
        ["speech", text, voice] => media::generate(&client::root()?, "speech", text, voice),
        [kind @ ("image" | "speech" | "video"), text] => {
            media::generate(&client::root()?, kind, text, "")
        }
        ["upload", source, paths @ ..] if !paths.is_empty() => {
            client::upload(source, &[json!({"paths":paths})], true)
        }
        ["queue", source, items @ ..] if !items.is_empty() => client::upload(
            source,
            &items.iter().map(|p| json!(p)).collect::<Vec<_>>(),
            false,
        ),
        ["clipboard", text] => client::upload("clipboard", &[json!({"text":text})], true),
        ["error", source, error] => client::upload(source, &[json!({"error":error})], true),
        ["wait", id, event, ms] => {
            client::wait(id, event, ms.parse().map_err(|_| "expected timeout in ms")?)
        }
        ["lua", path] => lua::execute(Path::new(path)),
        _ => Err("see wf fixtures --help".into()),
    }
}

pub fn run(args: &[String]) -> Option<i32> {
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    match execute(words.strip_suffix(&["--json"]).unwrap_or(&words)) {
        Ok(mut json) => {
            json["ok"] = true.into();
            println!("{json}");
            Some(0)
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"error":error}));
            Some(1)
        }
    }
}
