//! Publishing the library: what the canvas holds that its published library does not, and the words a publish is
//! described with, so that a library version maps to code.
use serde_json::{json, Value};

/// The longest description a publish is given: it is the title of an entry in the canvas's history.
const LONGEST: usize = 600;

/// One unpublished change: the `Space` of the `Variable collections`, `Added`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub group: String,
    pub name: String,
    pub change: String,
}

impl Change {
    pub(crate) fn told(&self) -> Value {
        json!({ "group": self.group, "name": self.name, "change": self.change })
    }
}

/// `<commit> · Button (modified), Space (added)`, with the names that do not fit counted at the end.
pub(crate) fn description(commit: &str, changes: &[Change]) -> String {
    let mut text = format!("{commit} · ");
    for (at, one) in changes.iter().enumerate() {
        let named = format!("{}{} ({})", if at == 0 { "" } else { ", " }, one.name, one.change.to_lowercase());
        let rest = format!(" and {} more", changes.len() - at);
        if text.chars().count() + named.chars().count() + rest.chars().count() > LONGEST && at > 0 {
            return text + &rest;
        }
        text += &named;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{description, Change, LONGEST};

    fn change(name: &str, change: &str) -> Change {
        Change { group: "Components".into(), name: name.into(), change: change.into() }
    }

    #[test]
    fn given_two_changes_when_a_publish_is_described_then_the_words_open_with_the_commit_and_name_each_change() {
        // Given a modified button and an added collection, drawn from one commit
        let changes = [change("Button", "Modified"), change("Space", "Added")];

        // When the publish is described
        let said = description("947cd37af", &changes);

        // Then the commit comes first and each name says how it changed
        assert_eq!(said, "947cd37af · Button (modified), Space (added)");
    }

    #[test]
    fn given_more_changes_than_fit_when_a_publish_is_described_then_the_rest_are_counted_and_the_words_stay_short() {
        // Given 200 changed components with long names
        let changes: Vec<Change> = (0..200).map(|n| change(&format!("ComponentWithALongName{n}"), "Modified")).collect();

        // When the publish is described
        let said = description("947cd37af", &changes);

        // Then it names the first ones, counts the others, and fits the history's title
        let named = said.matches("(modified)").count();
        assert!(said.starts_with("947cd37af · ComponentWithALongName0 (modified), ") && said.ends_with(&format!(" and {} more", 200 - named)), "{said}");
        assert!(named > 5 && said.chars().count() <= LONGEST, "{named} names in {} characters", said.chars().count());
    }
}
