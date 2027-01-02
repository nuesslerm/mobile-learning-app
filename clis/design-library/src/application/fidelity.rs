//! How far each drawn state is from its web render: the state's crop of the sheet's picture against its crop of the
//! screen shot, texts compared as blocks because the two never set the same glyphs.
use super::{failed, Design, Failure};
use crate::domain::library::pixels::{blocked, blocks, crop, differing, numbers, pixels, rgb, web_texts, Placed};
use serde_json::{json, Value};
use std::path::Path;
use use_case::blocking::{Handler, Message};

pub struct MeasureFidelity<'a> {
    pub layers: &'a Path,
    pub sheet: &'a Path,
    pub boxes: &'a Path,
    /// Where each state's crops are kept, when they are.
    pub out: Option<&'a Path>,
    pub usage: &'static str,
}

impl Message for MeasureFidelity<'_> {
    type Output = Value;
    type Error = Failure;
}

impl Handler<MeasureFidelity<'_>> for Design {
    fn handle(&mut self, ask: MeasureFidelity<'_>) -> Result<Value, Failure> {
        let threshold = self.canvas.record(ask.usage)?.stored["threshold"].as_f64().unwrap_or(0.01);
        let all = self.showcase.captured(ask.layers)?;
        let sheet = self.canvas.picture(ask.sheet, "screenshot the sheet again, at its full size")?;
        let answer = self.canvas.answer(ask.boxes, ask.usage, "save what the sheet script answered, as it is")?;
        let (mut rows, mut over, mut missing) = (Vec::new(), Vec::new(), Vec::new());
        for s in &all {
            let name = format!("{}.{}", s.item, s.state);
            let (origin, root, dpr) = (&s.capture["origin"], &s.capture["root"], s.capture["screen"]["dpr"].as_f64().unwrap_or(1.0));
            let Some(on_screen) = pixels([&origin["x"], &origin["y"], &root["width"], &root["height"]], dpr) else {
                return Err(failed(format!("the capture of {name} does not say where the element stood"), "capture it again: wf browser layers records the origin"));
            };
            let tile = &answer["boxes"][&name];
            let (Some(on_sheet), Some(shot)) = (pixels([&tile[0], &tile[1], &tile[2], &tile[3]], 1.0), self.showcase.shot(ask.layers, &name)) else {
                missing.push(name);
                continue;
            };
            let web = crop(&shot?, on_screen);
            let figma = crop(&sheet, on_sheet);
            let mut set = Vec::new();
            web_texts(root, dpr, &mut set);
            let drawn = answer["texts"][&name].as_array().into_iter().flatten();
            let redrawn: Vec<Placed> = drawn.filter_map(|text| Some((numbers([&text[0], &text[1], &text[2], &text[3]])?, rgb(&text[4])))).collect();
            let (on_web, on_figma) = blocks(&set, &redrawn);
            let (glyphs, ..) = differing(&figma, &web);
            let judged = (blocked(&web, &on_web), blocked(&figma, &on_figma));
            let (changed, width, height) = differing(&judged.1, &judged.0);
            let share = |count: usize| ((count as f64 / (width * height).max(1) as f64) * 10_000.0).round() / 10_000.0;
            if let Some(out) = ask.out {
                for (image, kind) in [(&judged.0, "web"), (&judged.1, "figma"), (&web, "web.drawn"), (&figma, "figma.drawn")] {
                    self.showcase.keep(image, &out.join(format!("{name}.{kind}.png")))?;
                }
            }
            if share(changed) > threshold {
                over.push(name.clone());
            }
            rows.push(json!({ "state": name, "width": width, "height": height, "texts": on_web.len(), "changed": changed, "share": share(changed), "glyphs": share(glyphs) }));
        }
        let pass = over.is_empty() && missing.is_empty();
        Ok(json!({ "threshold": threshold, "states": rows, "failed": over, "missing": missing, "pass": pass }))
    }
}
