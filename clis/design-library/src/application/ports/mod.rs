//! What the use cases need from outside: a canvas to draw on and read back, and the showcase the drawings come from.
mod canvas;
mod showcase;

pub use canvas::{Canvas, Package, Place, Plan, Record};
pub use showcase::{Showcase, Shown, Sources};
