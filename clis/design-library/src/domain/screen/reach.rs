//! Which screens a crawl of the showcase reached that no declared state of the same item starts on.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One declared state crawled from its own page.
pub struct Crawl {
    pub item: String,
    pub state: String,
    /// The screen the state's page settles on.
    pub start: String,
    /// Every step the crawl took: the screen it was on, the control it used, the screen that led to.
    pub steps: Vec<(String, String, String)>,
    /// The screens that no longer show the specimen: the control led out of the showcase.
    pub away: BTreeSet<String>,
}

/// A screen no declared state of the item starts on, with the shortest way the crawl found to it.
#[derive(Debug, PartialEq)]
pub struct Reached {
    pub item: String,
    pub from: String,
    pub via: Vec<String>,
    pub screen: String,
    pub away: bool,
}

/// Each such screen once per item, in the order the crawls met it. Nothing is followed past a screen that left the showcase.
pub fn undeclared(crawls: &[Crawl]) -> Vec<Reached> {
    let mut declared: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for crawl in crawls {
        declared.entry(&crawl.item).or_default().insert(&crawl.start);
    }
    let mut met: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut found = Vec::new();
    for crawl in crawls {
        let mut ways: BTreeMap<&str, Vec<String>> = BTreeMap::from([(crawl.start.as_str(), Vec::new())]);
        let mut next = VecDeque::from([crawl.start.as_str()]);
        while let Some(at) = next.pop_front() {
            for (_, via, to) in crawl.steps.iter().filter(|(from, _, _)| from == at) {
                if ways.contains_key(to.as_str()) {
                    continue;
                }
                let way: Vec<String> = ways[at].iter().chain([via]).cloned().collect();
                let away = crawl.away.contains(to);
                if (away || !declared[crawl.item.as_str()].contains(to.as_str())) && met.insert((&crawl.item, to)) {
                    found.push(Reached { item: crawl.item.clone(), from: crawl.state.clone(), via: way.clone(), screen: to.clone(), away });
                }
                ways.insert(to, way);
                if !away {
                    next.push_back(to);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crawl(name: &str, start: &str, steps: &[(&str, &str, &str)], away: &[&str]) -> Crawl {
        let (item, state) = name.split_once('.').unwrap();
        let steps = steps.iter().map(|(from, via, to)| (from.to_string(), via.to_string(), to.to_string())).collect();
        Crawl { item: item.into(), state: state.into(), start: start.into(), steps, away: away.iter().map(|one| one.to_string()).collect() }
    }

    #[test]
    fn given_two_declared_states_when_a_crawl_reaches_one_from_the_other_and_a_third_screen_then_only_the_third_is_reported_with_its_way() {
        // Given a menu whose closed state opens into its declared open state, and whose open state leads on to a screen of its own
        let closed = crawl("menu.closed", "closed", &[("closed", "Open", "open"), ("open", "Share", "shared")], &[]);
        let open = crawl("menu.open", "open", &[("open", "Share", "shared")], &[]);
        // When the crawls are judged
        let found = undeclared(&[closed, open]);
        // Then the screen no state starts on is reported once, by the shortest way of the first crawl that met it
        assert_eq!(found, [Reached { item: "menu".into(), from: "closed".into(), via: vec!["Open".into(), "Share".into()], screen: "shared".into(), away: false }]);
    }

    #[test]
    fn given_a_control_that_leaves_the_showcase_when_judged_then_it_is_reported_as_away_and_nothing_beyond_it_is() {
        // Given a row whose link leads to a page without the specimen, and that page leads further
        let row = crawl("row.default", "row", &[("row", "Open problem", "problem"), ("problem", "Run", "console")], &["problem", "console"]);
        // And another item that starts on the same screen fingerprint as the row's destination
        let other = crawl("hero.default", "problem", &[], &[]);
        // When the crawls are judged
        let found = undeclared(&[row, other]);
        // Then the way out is reported as away, and the screen behind it is not reported at all
        assert_eq!(found, [Reached { item: "row".into(), from: "default".into(), via: vec!["Open problem".into()], screen: "problem".into(), away: true }]);
    }
}
