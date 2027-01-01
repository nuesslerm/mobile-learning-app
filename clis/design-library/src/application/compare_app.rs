//! Each of the app's screens on the iPhone compared with the same screen in the browser.
use super::draw_app::AppScreens;
use super::pairs::pairs;
use super::{failed, Failure};
use crate::domain::app::twins::compare;
use crate::domain::library::structure::label;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use use_case::blocking::{Handler, Message};

pub struct CompareApp<'a> {
    pub skins: &'a [&'a str],
    /// Only the screens whose name holds this.
    pub only: Option<&'a str>,
    /// The file the whole report goes to.
    pub out: &'a Path,
}

impl Message for CompareApp<'_> {
    type Output = Value;
    type Error = Failure;
}

/// The same finding on several screens, which has one cause.
#[derive(Default)]
struct Shared {
    screens: usize,
    skins: Vec<String>,
    first: Value,
}

impl Handler<CompareApp<'_>> for AppScreens {
    fn handle(&mut self, CompareApp { skins, only, out }: CompareApp<'_>) -> Result<Value, Failure> {
        let (pairs, unpaired) = pairs(&*self.visits, skins, only)?;
        let (mut screens, mut shared) = (Vec::new(), BTreeMap::<(String, String), Shared>::new());
        let (mut matched, mut alike) = (0, 0);
        for pair in &pairs {
            let compared = compare(&self.visits.elements(&pair.ios)?, &self.visits.elements(&pair.web)?, &self.visits.layers(&pair.web)?);
            matched += compared.matched;
            alike += usize::from(compared.findings.is_empty());
            let skin = label(&pair.skin).to_string();
            let mut told = Vec::new();
            for one in &compared.findings {
                let key = ["element", "finding"].map(|key| one[key].as_str().unwrap_or_default().to_string());
                // Rows of one list are one element many times over.
                if told.contains(&key) {
                    continue;
                }
                let [element, finding] = key.clone();
                told.push(key);
                let all = shared.entry((element, finding)).or_default();
                if all.screens == 0 {
                    all.first = json!({ "screen": pair.name, "off": one["off"], "ios": one["ios"], "web": one["web"] });
                }
                all.screens += 1;
                if !all.skins.contains(&skin) {
                    all.skins.push(skin.clone());
                }
            }
            screens.push(json!({ "screen": pair.name, "id": pair.id, "skin": pair.skin, "matched": compared.matched, "findings": compared.findings }));
        }
        let mut elements: Vec<(usize, Value)> = shared.into_iter().map(|((element, finding), all)| (all.screens, json!({ "element": element, "finding": finding, "screens": all.screens, "skins": all.skins, "first": all.first }))).collect();
        elements.sort_by_key(|(screens, _)| std::cmp::Reverse(*screens));
        let elements: Vec<Value> = elements.into_iter().map(|(_, one)| one).collect();
        let report = json!({ "schema": "design-twins/1", "elements": elements, "screens": screens, "unpaired": unpaired });
        let text = serde_json::to_string_pretty(&report).map_err(|e| failed(e.to_string(), "report this"))?;
        self.canvas.hand_over(&(text + "\n"), out, "give --out a file that can be written")?;
        Ok(json!({ "report": out, "compared": screens.len(), "alike": alike, "matched": matched, "different": elements.len(), "most": elements.iter().take(10).collect::<Vec<_>>(), "unpaired": unpaired }))
    }
}
