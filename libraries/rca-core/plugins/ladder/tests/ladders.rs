//! The ladders the shipped record gives on a catalogue and offers pinned on 2027-01-01.
use rca_ladder::entry::{entry_results, passed};
use rca_ladder::subscription::subscriptions;
use rca_ladder::table::{Catalogue, ModelTable, Offers, Row, JOB_TYPES};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
struct Pinned {
    offers: Offers,
    catalogue: Catalogue,
}

#[test]
fn given_the_shipped_record_when_the_ladders_are_built_then_every_job_type_has_two_subscriptions_and_runs_its_cheapest_model_first() {
    // Given what each subscription offered and the catalogue said on one day, and the entry tests each model passed
    let pinned: Pinned = serde_json::from_str(include_str!("fixtures/pinned.json")).unwrap();
    let held = subscriptions();
    let table = ModelTable::build(&held, &pinned.offers, &pinned.catalogue, &passed(&entry_results()));

    // When the table gives its ladders
    let ladders = table.ladders(&held).ladders;

    for job in JOB_TYPES {
        let rungs: Vec<&Row> = ladders[job].iter().map(|model| table.rows.iter().find(|r| r.model == *model).unwrap()).collect();

        // Then a used-up subscription leaves the job type another one
        let pools: BTreeSet<&str> = rungs.iter().map(|r| r.subscription.as_str()).collect();
        assert!(pools.len() >= 2, "{job}: {:?}", ladders[job]);

        // And each rung passed the job type and costs no less than the one before it
        let price = |r: &Row| (r.billing, r.facts.as_ref().and_then(|f| f.price).map_or(f64::INFINITY, |p| p.blended()));
        assert!(rungs.iter().all(|r| r.passed.contains(job) && r.automatic), "{job}: {:?}", ladders[job]);
        assert!(rungs.windows(2).all(|pair| price(pair[0]) <= price(pair[1])), "{job}: {:?}", ladders[job]);
    }
}
