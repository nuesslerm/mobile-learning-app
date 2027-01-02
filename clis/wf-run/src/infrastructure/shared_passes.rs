use crate::domain::{Saved, Target};
use build_cache::cache::{saved_results, SavedResults};

/// The targets that passed on this machine or, by the shared store, on any other.
pub fn of(targets: &[&Target]) -> Result<Saved, String> {
    let elsewhere: Vec<String> = targets.iter().filter(|t| !t.saved && !t.hash.is_empty()).map(|t| t.hash.clone()).collect();
    match saved_results(&elsewhere)? {
        SavedResults::Off(why) => Ok(Saved::Off(why)),
        SavedResults::Found(hashes) => Ok(Saved::Known(targets.iter().filter(|t| t.saved || hashes.contains(&t.hash)).map(|t| t.id.clone()).collect())),
    }
}
