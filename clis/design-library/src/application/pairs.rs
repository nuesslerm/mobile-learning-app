//! The screens both platforms captured, which is what there is to compare.
use super::ports::Visits;
use super::{failed, Failure};
use crate::domain::app::pages::{cell_name, Cell, Listed, Platform, Visit};
use crate::domain::library::structure::label;
use serde_json::{json, Value};

pub(super) struct Pair {
    pub(super) id: String,
    /// The screen and its skin in words.
    pub(super) name: String,
    pub(super) skin: String,
    pub(super) ios: Cell,
    pub(super) web: Cell,
}

fn cell(screen: &Listed, visit: &Visit) -> Cell {
    Cell { platform: visit.platform, skin: visit.skin.clone(), screen: screen.id.clone(), page: String::new(), section: screen.route.clone(), name: cell_name(screen, visit) }
}

/// Each listed screen in each skin that both platforms captured, and the others as `{screen, why}`. `only` keeps the screens whose name holds it.
pub(super) fn pairs(visits: &dyn Visits, skins: &[&str], only: Option<&str>) -> Result<(Vec<Pair>, Vec<Value>), Failure> {
    let (listed, made) = (visits.listed()?, visits.visits()?);
    let (mut pairs, mut unpaired) = (Vec::new(), Vec::new());
    for skin in skins {
        let of = |platform: Platform| made.iter().find(|visit| visit.platform == platform && visit.skin == *skin);
        let (Some(ios), Some(web)) = (of(Platform::Ios), of(Platform::Web)) else {
            return Err(failed(format!("no visit of {skin} on both platforms"), "visit the skin on both, or name the skins to compare: --skins <id>,..."));
        };
        for screen in listed.iter().filter(|one| only.is_none_or(|part| one.name.contains(part))) {
            let name = format!("{} · {}", screen.name, label(skin));
            let why = [ios, web].into_iter().find_map(|visit| match visit.missed.get(&screen.id) {
                Some(None) => None,
                Some(Some(why)) => Some(format!("{}: {why}", visit.platform.label())),
                None => Some(format!("{}: the visit was not sent here", visit.platform.label())),
            });
            match why {
                Some(why) => unpaired.push(json!({ "screen": name, "why": why })),
                None => pairs.push(Pair { id: screen.id.clone(), name, skin: skin.to_string(), ios: cell(screen, ios), web: cell(screen, web) }),
            }
        }
    }
    Ok((pairs, unpaired))
}
