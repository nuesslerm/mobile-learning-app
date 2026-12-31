//! Judging one skin's frame of a screen drawn from library instances: its layout defects, each box against the real
//! screen, what its author set by hand, and, given two pictures, how many pixels differ.
use super::ports::{Canvas, Showcase};
use super::{failed, Failure};
use crate::domain::library::pixels::{averaged, differing};
use crate::domain::library::tree::{set_name, State};
use crate::domain::screen::judge::{by_hand, judge, Specimens};
use serde_json::{json, Value};
use std::path::Path;

pub struct Check<'a> {
    /// What the reader of the page answered.
    pub screens: &'a Path,
    pub skin: &'a str,
    /// The skin the app ships in: the other skins' screens are compared with its screen.
    pub base: &'a str,
    pub layers: &'a Path,
    pub base_layers: Option<&'a Path>,
    pub real: &'a Path,
    pub drawn_shot: Option<&'a Path>,
    pub real_shot: Option<&'a Path>,
    pub usage: &'static str,
}

fn by_set(captures: &[State]) -> Specimens<'_> {
    captures.iter().map(|state| ((set_name(&state.item), state.state.clone()), &state.capture["root"])).collect()
}

pub fn check(canvas: &dyn Canvas, showcase: &dyn Showcase, ask: &Check) -> Result<Value, Failure> {
    let (skin, base, usage) = (ask.skin, ask.base, ask.usage);
    let saved = "save what the script of wf design screen answered as it is";
    let answer = canvas.answer(ask.screens, saved, saved)?;
    let all = answer["screens"].as_array().map(Vec::as_slice).unwrap_or_default();
    let of = |wanted: &str| {
        let found = all.iter().find(|screen| screen["skins"] == json!([wanted]));
        let held: Vec<String> = all.iter().map(|screen| format!("{} {}", screen["name"], screen["skins"])).collect();
        found.ok_or_else(|| failed(format!("no screen drawn in the skin {wanted} alone; the answer holds: {}", held.join(", ")), "draw the screen once per skin, every instance bound to the skin's mode, then read it again"))
    };
    let drawn = of(skin)?;
    let captures = showcase.captured(ask.layers)?;
    let base_captures = match (skin == base, ask.base_layers) {
        (true, _) => Vec::new(),
        (false, Some(dir)) => showcase.captured(dir)?,
        (false, None) => return Err(failed(format!("want --base-layers <dir>: the captures of the skin {base}, which say what its tap targets are"), usage)),
    };
    let (specimens, base_specimens) = (by_set(&captures), by_set(&base_captures));
    let against = if skin == base { None } else { Some((of(base)?, &base_specimens)) };
    let real = showcase.screen(ask.real)?;
    if !real["root"].is_object() {
        return Err(failed("the real screen's capture has no root layer", "capture it again with wf browser layers --out"));
    }
    let mut result = judge(drawn, against, &specimens, &real["root"]).map_err(|e| failed(e, usage))?;
    let [unbound, foreign] = by_hand(drawn, &showcase.tokens()?);
    if !(unbound.is_empty() && foreign.is_empty()) {
        result["pass"] = json!(false);
    }
    result["unbound"] = json!(unbound);
    result["foreign"] = json!(foreign);
    result["skin"] = json!(skin);
    result["base"] = json!(against.map(|_| base));
    result["pixels"] = match (ask.drawn_shot, ask.real_shot) {
        (Some(frame), Some(app)) => {
            let next = "give both pictures as PNG: the frame's screenshot, and the real screen's at that size or a whole multiple of it";
            let frame = canvas.picture(frame, next)?;
            let (changed, width, height) = differing(&frame, &averaged(showcase.picture(app, next)?, frame.width, frame.height));
            json!({ "changed": changed, "of": width * height, "share": changed as f64 / (width * height).max(1) as f64 })
        }
        (None, None) => Value::Null,
        _ => return Err(failed("want both --figma-shot <png> and --real-shot <png>, or neither", usage)),
    };
    Ok(result)
}
