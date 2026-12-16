//! `POST /api/tamil/check`: marks a handwritten Tamil letter (`routes/tamilCheck.ts`). The app sends the ink as an SVG, black strokes on
//! white with no template and no guide, because a model shown the answer beside the attempt marks the answer; this rasterises it and
//! puts it to the vision model with the letter it was supposed to be. The verdict is advice, not a gate: `ok` and a score out of 100,
//! one line of what it sees, and one line of what to fix.

use super::{respond, truthy, Call};
use remote_chat_agent_render::tamil;
use rca_service_core::domain::util::js_string;
use rca_service_core::domain::voice_dsl::is_js_space;
use rca_service_core::application::ask::Question;
use rca_service_core::application::runs::AttachedFile;
use rca_service_core::application::log;
use axum::response::Response;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const MAX_SVG_CHARS: usize = 2_000_000;

pub async fn check(Call { app, body, .. }: Call) -> Response {
    let body = body.unwrap_or_else(|| json!({}));
    let field = |name: &str| body.get(name).filter(|v| !v.is_null());
    let glyph = field("glyph").filter(|v| truthy(v)).map(js_string);
    let svg = field("svg").and_then(Value::as_str).filter(|s| !s.is_empty());
    let (Some(glyph), Some(svg)) = (glyph, svg) else {
        return respond(400, &json!({ "error": "glyph and svg are required" }));
    };
    if svg.encode_utf16().count() > MAX_SVG_CHARS {
        return respond(413, &json!({ "error": "that is a lot of ink" }));
    }
    if !svg.trim_start_matches(is_js_space).starts_with("<svg") {
        return respond(400, &json!({ "error": "svg must be an <svg> document" }));
    }

    let character_id = field("characterId");
    let started = Instant::now();
    let marked = async {
                let (vector, glyph_for_png) = (svg.to_string(), glyph.clone());
        let png = tokio::task::spawn_blocking(move || tamil::rasterise(&vector, &glyph_for_png)).await.map_err(|e| e.to_string())??;
        let transliteration = field("transliteration").map(js_string).unwrap_or_default();
        let question = tamil::prompt(&glyph, &transliteration, tamil::is_word(character_id));
        let name = format!("{}.png", character_id.map_or_else(|| "letter".to_string(), js_string));
        let question = Question {
            prompt: format!("{question}\n\nThe handwriting is the attached image file {name}."),
            files: vec![AttachedFile { path: name.clone(), content: png }],
            attach: vec![name],
            shape: "judge:vision".into(),
            models: Vec::new(),
            caller: "tamil-check".into(),
            deadline: Duration::from_secs(120),
        };
        let reply = app.ask.ask(question).await.map_err(|f| f.message())?;
        tamil::parse_verdict(reply.text.trim())
    }
    .await;
    let elapsed = started.elapsed().as_millis() as u64;
    match marked {
        Ok(verdict) => {
            log::info!("tamil.check.marked", characterId = character_id, score = verdict["score"].clone(), ok = verdict["ok"].clone(), elapsedMs = elapsed);
            respond(200, &verdict)
        }
        Err(message) => {
            log::warn!("tamil.check.failed", characterId = character_id, err = message, elapsedMs = elapsed);
            respond(502, &json!({ "error": message }))
        }
    }
}
