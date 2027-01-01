//! What the use cases need from outside: a canvas to draw on and read back, the showcase the library is drawn from, the visits the app's screens are,
//! and the models that judge them.
mod canvas;
mod judges;
mod showcase;
mod visits;

pub use canvas::{Canvas, Package, Place, Plan, Record};
pub use judges::{Judge, Judges, Question};
pub use showcase::{Showcase, Shown, Sources};
pub use visits::Visits;
