//! The canvas double: a `figma` global a drawing script runs on under Node, so a test reads what the script drew.
pub const CANVAS: &str = include_str!("canvas_double.mts");

#[cfg(test)]
pub(crate) mod ports;
