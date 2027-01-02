//! Publishing the library from the canvas: what is unpublished, and a publish whose description names the commit the
//! showcase was at, so a library version maps to code.
use super::{Design, Failure};
use crate::domain::library::publish::{description, Change};
use serde_json::{json, Value};
use use_case::blocking::{Handler, Message};

fn told(changes: &[Change]) -> Vec<Value> {
    changes.iter().map(Change::told).collect()
}

/// What the canvas holds that its published library does not.
pub struct ListUnpublished;

impl Message for ListUnpublished {
    type Output = Value;
    type Error = Failure;
}

impl Handler<ListUnpublished> for Design {
    fn handle(&mut self, _: ListUnpublished) -> Result<Value, Failure> {
        let changes = self.canvas.unpublished()?;
        Ok(json!({ "unpublished": changes.len(), "changes": told(&changes) }))
    }
}

/// Publishes every unpublished change under the commit the showcase is at.
pub struct PublishLibrary;

impl Message for PublishLibrary {
    type Output = Value;
    type Error = Failure;
}

impl Handler<PublishLibrary> for Design {
    fn handle(&mut self, _: PublishLibrary) -> Result<Value, Failure> {
        let commit = self.showcase.revision()?;
        let (published, entry) = self.canvas.publish(&|changes| description(&commit, changes))?;
        let said = (!published.is_empty()).then(|| description(&commit, &published));
        Ok(json!({ "published": published.len(), "commit": commit, "description": said, "history": entry, "changes": told(&published) }))
    }
}

/// Records the canvas showing each node in turn.
pub struct FilmNodes(pub Vec<String>);

impl Message for FilmNodes {
    type Output = Value;
    type Error = Failure;
}

impl Handler<FilmNodes> for Design {
    fn handle(&mut self, FilmNodes(nodes): FilmNodes) -> Result<Value, Failure> {
        self.canvas.film(&nodes)?;
        Ok(json!({ "filmed": nodes }))
    }
}

/// Has the canvas's owner sign in, where a publish runs under a saved sign-in.
pub struct SignIn;

impl Message for SignIn {
    type Output = Value;
    type Error = Failure;
}

impl Handler<SignIn> for Design {
    fn handle(&mut self, _: SignIn) -> Result<Value, Failure> {
        Ok(json!({ "signed_in": self.canvas.sign_in()? }))
    }
}

#[cfg(test)]
mod tests {
    use super::{ListUnpublished, PublishLibrary};
    use crate::domain::library::publish::Change;
    use crate::testing::ports::{design, GivenShowcase, MemoryCanvas};
    use serde_json::json;

    #[test]
    fn given_two_unpublished_changes_when_the_library_is_published_then_the_history_names_the_commit_and_both_and_nothing_is_left() {
        // Given a canvas with a modified button and an added collection, and a showcase at one commit
        let canvas = MemoryCanvas::recorded(json!({}));
        let change = |group: &str, name: &str, change: &str| Change { group: group.into(), name: name.into(), change: change.into() };
        *canvas.unpublished.borrow_mut() = vec![change("Components", "Button", "Modified"), change("Variable collections", "Space", "Added")];
        let showcase = GivenShowcase { revision: "947cd37af", ..GivenShowcase::default() };

        // When what is unpublished is asked for, and then the library is published
        let before = design(&canvas, &showcase).run(ListUnpublished).map_err(|f| f.error).unwrap();
        let result = design(&canvas, &showcase).run(PublishLibrary).map_err(|f| f.error).unwrap();

        // Then both changes were listed, and the history holds one entry that names the commit and each of them
        assert_eq!((&before["unpublished"], &before["changes"][1]), (&json!(2), &json!({ "group": "Variable collections", "name": "Space", "change": "Added" })));
        assert_eq!(*canvas.history.borrow(), ["947cd37af · Button (modified), Space (added)"]);
        assert_eq!((&result["published"], &result["commit"], &result["history"]), (&json!(2), &json!("947cd37af"), &json!("947cd37af · Button (modified), Space (added)")));

        // When it is published again
        let again = design(&canvas, &showcase).run(PublishLibrary).map_err(|f| f.error).unwrap();

        // Then nothing is published and the history gains no entry
        assert_eq!((&again["published"], &again["description"], canvas.history.borrow().len()), (&json!(0), &json!(null), 1));
    }
}
