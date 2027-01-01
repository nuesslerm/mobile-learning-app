use crate::application::Failure;
use crate::domain::app::journeys::Link;
use crate::domain::app::pages::{Cell, Listed, Visit};
use serde_json::Value;
use std::path::Path;

/// What visits of the app's screens left behind: the list they worked through, and what each screen looked like.
pub trait Visits {
    /// The screens to draw, most important first.
    fn listed(&self) -> Result<Vec<Listed>, Failure>;
    /// How the screens of the list lead to each other.
    fn links(&self) -> Result<Vec<Link>, Failure>;
    fn visits(&self) -> Result<Vec<Visit>, Failure>;
    /// The elements an iPhone listed on a captured screen.
    fn elements(&self, cell: &Cell) -> Result<Value, Failure>;
    /// The layers a browser drew a captured screen from.
    fn layers(&self, cell: &Cell) -> Result<Value, Failure>;
    /// A captured screen's screenshot, as the PNG the device gave in base 64.
    fn shot(&self, cell: &Cell) -> Result<String, Failure>;
    /// The pairs of a record `wf design judge` wrote.
    fn verdicts(&self, file: &Path) -> Result<Vec<Value>, Failure>;
}
