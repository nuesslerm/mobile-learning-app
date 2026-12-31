//! Publishing the library from the canvas: what is unpublished, and a publish whose description names the commit the
//! showcase was at, so a library version maps to code.
use super::ports::{Canvas, Showcase};
use super::Failure;
use crate::domain::library::publish::{description, Change};
use serde_json::{json, Value};

fn told(changes: &[Change]) -> Vec<Value> {
    changes.iter().map(Change::told).collect()
}

pub fn unpublished(canvas: &dyn Canvas) -> Result<Value, Failure> {
    let changes = canvas.unpublished()?;
    Ok(json!({ "unpublished": changes.len(), "changes": told(&changes) }))
}

pub fn publish(canvas: &dyn Canvas, showcase: &dyn Showcase) -> Result<Value, Failure> {
    let commit = showcase.revision()?;
    let (published, entry) = canvas.publish(&|changes| description(&commit, changes))?;
    let said = (!published.is_empty()).then(|| description(&commit, &published));
    Ok(json!({ "published": published.len(), "commit": commit, "description": said, "history": entry, "changes": told(&published) }))
}

pub fn sign_in(canvas: &dyn Canvas) -> Result<Value, Failure> {
    Ok(json!({ "signed_in": canvas.sign_in()? }))
}

#[cfg(test)]
mod tests {
    use super::{publish, unpublished};
    use crate::domain::library::publish::Change;
    use crate::testing::ports::{GivenShowcase, MemoryCanvas};
    use serde_json::json;

    #[test]
    fn given_two_unpublished_changes_when_the_library_is_published_then_the_history_names_the_commit_and_both_and_nothing_is_left() {
        // Given a canvas with a modified button and an added collection, and a showcase at one commit
        let canvas = MemoryCanvas::recorded(json!({}));
        let change = |group: &str, name: &str, change: &str| Change { group: group.into(), name: name.into(), change: change.into() };
        *canvas.unpublished.borrow_mut() = vec![change("Components", "Button", "Modified"), change("Variable collections", "Space", "Added")];
        let showcase = GivenShowcase { revision: "947cd37af", ..GivenShowcase::default() };

        // When what is unpublished is asked for, and then the library is published
        let before = unpublished(&canvas).map_err(|f| f.error).unwrap();
        let result = publish(&canvas, &showcase).map_err(|f| f.error).unwrap();

        // Then both changes were listed, and the history holds one entry that names the commit and each of them
        assert_eq!((&before["unpublished"], &before["changes"][1]), (&json!(2), &json!({ "group": "Variable collections", "name": "Space", "change": "Added" })));
        assert_eq!(*canvas.history.borrow(), ["947cd37af · Button (modified), Space (added)"]);
        assert_eq!((&result["published"], &result["commit"], &result["history"]), (&json!(2), &json!("947cd37af"), &json!("947cd37af · Button (modified), Space (added)")));

        // When it is published again
        let again = publish(&canvas, &showcase).map_err(|f| f.error).unwrap();

        // Then nothing is published and the history gains no entry
        assert_eq!((&again["published"], &again["description"], canvas.history.borrow().len()), (&json!(0), &json!(null), 1));
    }
}
