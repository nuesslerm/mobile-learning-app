use crate::domain::{
    CrawlDocument, CrawlIdentity, CrawlInteraction, CrawlPath, CrawlSnapshot, CrawlStep,
    CrawlTransition, InteractionStatus,
};

#[tokio::test]
async fn given_a_recorded_journey_when_imported_twice_then_it_can_resume_and_query_in_order() {
    let store = crate::open(std::path::Path::new(":memory:")).await.unwrap();
    let steps = [
        CrawlStep {
            source: "start".into(),
            action: "open".into(),
            destination: "menu".into(),
        },
        CrawlStep {
            source: "menu".into(),
            action: "confirm".into(),
            destination: "done".into(),
        },
    ];
    let mut document = CrawlDocument {
        identity: CrawlIdentity {
            id: "crawl".into(),
            fixture: "settings".into(),
            platform: "browser".into(),
            build: "build".into(),
        },
        start: Some("start".into()),
        graph: "{\"start\":\"start\"}".into(),
        snapshots: ["start", "menu", "done"]
            .into_iter()
            .map(|fingerprint| CrawlSnapshot {
                fingerprint: fingerprint.into(),
                identity: "{}".into(),
                observation: None,
                screenshot: None,
            })
            .collect(),
        interactions: steps
            .iter()
            .map(|step| CrawlInteraction {
                screen: step.source.clone(),
                action: step.action.clone(),
                definition: "{}".into(),
                status: InteractionStatus::Verified,
                reason: None,
            })
            .collect(),
        transitions: steps
            .iter()
            .cloned()
            .map(|step| CrawlTransition {
                step,
                evidence: "{}".into(),
                before_screenshot: None,
                after_screenshot: None,
            })
            .collect(),
        paths: vec![CrawlPath {
            id: "route".into(),
            kind: "journey".into(),
            name: Some("confirm settings".into()),
            destination: "done".into(),
            completion: Some("{\"met\":true}".into()),
            steps: steps.to_vec(),
        }],
        observations: vec![],
    };
    assert!(store.save(&document, Some("source")).await.unwrap());
    let original_graph = document.graph.clone();
    document.graph = "{\"stale\":true}".into();
    assert!(!store.save(&document, Some("source")).await.unwrap());

    assert_eq!(store.graph("crawl").await.unwrap(), Some(original_graph));
    assert_eq!(
        store.journey("crawl", "confirm settings").await.unwrap(),
        document.paths
    );
}

#[tokio::test]
async fn given_a_missing_transition_destination_when_imported_then_the_transaction_leaves_no_graph()
{
    let store = crate::open(std::path::Path::new(":memory:")).await.unwrap();
    let document = CrawlDocument {
        identity: CrawlIdentity {
            id: "incomplete".into(),
            fixture: "settings".into(),
            platform: "browser".into(),
            build: "build".into(),
        },
        start: Some("start".into()),
        graph: "{}".into(),
        snapshots: vec![],
        interactions: vec![CrawlInteraction {
            screen: "start".into(),
            action: "open".into(),
            definition: "{}".into(),
            status: InteractionStatus::Verified,
            reason: None,
        }],
        transitions: vec![],
        paths: vec![],
        observations: vec![],
    };
    assert!(store
        .save(&document, Some("incomplete-source"))
        .await
        .is_err());
    assert_eq!(store.graph("incomplete").await.unwrap(), None);
}
