//! The canvas double: a `figma` global a drawing script runs on under Node, so a test reads what the script drew. And the
//! verbs over a canvas and a showcase held in memory.
use crate::api::{self, Wiring};
use crate::application::ports::{Place, Sources};
use crate::application::Design;
use serde_json::json;
use use_case::blocking::UseCase;

pub const CANVAS: &str = include_str!("canvas_double.mts");

pub(crate) mod ports;

const TOKENS: &str = "export const tokens = {\n  space: {\n    2: 8,\n  } as const,\n  size: {\n    sm: 13,\n  } as const,\n  radius: {\n    lg: 12,\n  } as const,\n} as const;\n";

/// One card in one skin, on a canvas that was never drawn.
struct InMemory;

impl Wiring for InMemory {
    fn design(&self, _: Place, _: Sources) -> UseCase<Design> {
        let card = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24 });
        let showcase = ports::GivenShowcase { captures: vec![("card", "default", card)], tokens: TOKENS, ..ports::GivenShowcase::default() };
        ports::design(&ports::MemoryCanvas::recorded(json!({ "skins": { "orca": {} } })), &showcase)
    }
}

/// `wf design <args>` with no Figma, no browser and no file.
pub fn run(args: &[String]) -> Option<i32> {
    api::run(args, &InMemory)
}
