use super::ports::{Answer, Kept, Listing, Prices};
use rca_ladder::subscription::Subscription;

const HOUR_MS: i64 = 60 * 60 * 1000;
const DAY_MS: i64 = 24 * HOUR_MS;

/// A source that did not answer, and why; what it said last is used in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Miss {
    pub source: String,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LookedUp {
    pub answer: Answer,
    pub misses: Vec<Miss>,
}

/// The answer of today, or a new one when there is none or `refresh` asks for it.
pub fn look_up(held: &[Subscription], prices: &dyn Prices, listing: &dyn Listing, kept: &dyn Kept, now_ms: i64, refresh: bool) -> LookedUp {
    let last = kept.read().unwrap_or_default();
    let of_today = (0..DAY_MS).contains(&(now_ms - last.asked_at)) && held.iter().all(|s| last.offers.contains_key(&s.name));
    if of_today && !refresh {
        return LookedUp { answer: last, misses: Vec::new() };
    }
    let mut misses = Vec::new();
    let mut answer = Answer { asked_at: now_ms, ..last };
    match prices.catalogue(held) {
        Ok(catalogue) => answer.catalogue = catalogue,
        Err(why) => misses.push(Miss { source: "catalogue".into(), why }),
    }
    for (name, offered) in listing.offers(held) {
        match offered {
            Ok(models) => {
                answer.offers.insert(name, models);
            }
            Err(why) => {
                answer.offers.entry(name.clone()).or_default();
                misses.push(Miss { source: name, why });
            }
        }
    }
    if !misses.is_empty() {
        // Asked again in an hour: a login that came back should not wait a day, and a dead one should not slow every run.
        answer.asked_at = now_ms - DAY_MS + HOUR_MS;
    }
    if let Err(why) = kept.write(&answer) {
        misses.push(Miss { source: "kept answer".into(), why });
    }
    LookedUp { answer, misses }
}

#[cfg(test)]
mod tests {
    use super::{look_up, HOUR_MS};
    use crate::application::ports::{Answer, Kept, Listing, Prices};
    use rca_ladder::subscription::{subscriptions, Subscription};
    use rca_ladder::table::{Catalogue, Facts};
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, BTreeSet};

    const NOW: i64 = 1_798_764_000_000;

    /// Every source at once: the subscriptions that answer with one model each, and how often they were asked.
    #[derive(Default)]
    struct Sources {
        answering: BTreeSet<String>,
        asked: Cell<usize>,
        kept: RefCell<Option<Answer>>,
    }

    impl Prices for Sources {
        fn catalogue(&self, _: &[Subscription]) -> Result<Catalogue, String> {
            Ok(BTreeMap::from([("p/m".to_string(), Facts::default())]))
        }
    }

    impl Listing for Sources {
        fn offers(&self, held: &[Subscription]) -> BTreeMap<String, Result<BTreeSet<String>, String>> {
            self.asked.set(self.asked.get() + 1);
            let answer = |name: &str| if self.answering.contains(name) { Ok(BTreeSet::from(["m".to_string()])) } else { Err("signed out".to_string()) };
            held.iter().map(|s| (s.name.clone(), answer(&s.name))).collect()
        }
    }

    impl Kept for Sources {
        fn read(&self) -> Option<Answer> {
            self.kept.borrow().clone()
        }

        fn write(&self, answer: &Answer) -> Result<(), String> {
            *self.kept.borrow_mut() = Some(answer.clone());
            Ok(())
        }
    }

    #[test]
    fn given_a_login_that_never_answered_when_looked_up_then_it_offers_nothing_and_the_others_are_used() {
        let held = subscriptions().subscriptions;
        let sources = Sources { answering: ["minimax".to_string()].into(), ..Sources::default() };
        let found = look_up(&held, &sources, &sources, &sources, NOW, false);
        assert_eq!(found.answer.offers["minimax"].len(), 1);
        assert!(found.answer.offers["codex"].is_empty());
        assert_eq!(found.misses.len(), held.len() - 1);
    }

    #[test]
    fn given_a_kept_answer_when_a_subscription_is_added_then_the_sources_are_asked_at_once() {
        // Given an answer of today for all but one subscription
        let held = subscriptions().subscriptions;
        let sources = Sources { answering: held.iter().map(|s| s.name.clone()).collect(), ..Sources::default() };
        look_up(&held[1..], &sources, &sources, &sources, NOW, false);

        // When the full list is looked up an hour later
        let found = look_up(&held, &sources, &sources, &sources, NOW + HOUR_MS, false);

        // Then it was asked, and a third lookup is not
        assert!(found.answer.offers.contains_key(&held[0].name));
        look_up(&held, &sources, &sources, &sources, NOW + 2 * HOUR_MS, false);
        assert_eq!(sources.asked.get(), 2);
    }
}
