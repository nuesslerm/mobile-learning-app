use crate::domain::{
    CrawlDocument, CrawlIdentity, CrawlInteraction, CrawlPath, CrawlSnapshot, CrawlStep,
    CrawlTransition, InteractionStatus, ScreenshotArchive, ScreenshotMember, ScreenshotReference,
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
                screenshot_sha256: None,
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
    document.snapshots[2].screenshot = Some("crawl-screenshots/workspace/done.png".into());
    document.snapshots[2].screenshot_sha256 = Some("source-image".into());
    document.snapshots[1].screenshot = document.snapshots[2].screenshot.clone();
    document.snapshots[1].screenshot_sha256 = Some("earlier-image".into());
    document.snapshots[0].screenshot = document.snapshots[2].screenshot.clone();
    assert!(store.save(&document, Some("source")).await.unwrap());
    let original_graph = document.graph.clone();
    document.graph = "{\"stale\":true}".into();
    assert!(!store.save(&document, Some("source")).await.unwrap());

    assert_eq!(store.graph("crawl").await.unwrap(), Some(original_graph));
    assert_eq!(
        store.journey("crawl", "confirm settings").await.unwrap(),
        document.paths
    );

    document.paths.push(CrawlPath {
        id: "route-at-start".into(),
        kind: "journey".into(),
        name: Some("confirm settings".into()),
        destination: "start".into(),
        completion: None,
        steps: vec![],
    });
    for _ in 0..2 {
        assert!(store.save(&document, None).await.unwrap());
        assert_eq!(
            store.journey("crawl", "confirm settings").await.unwrap(),
            document.paths
        );
    }

    assert_eq!(store.image("crawl", "done").await.unwrap(), None);
    let image = ScreenshotMember {
        source: "crawl-screenshots/workspace/done.png".into(),
        member: "images/workspace.webp".into(),
        width: 400,
        height: 900,
        sha256: "image".into(),
        source_sha256: "source-image".into(),
    };
    let earlier_image = ScreenshotMember {
        member: "images/earlier.webp".into(),
        sha256: "earlier-webp".into(),
        source_sha256: "earlier-image".into(),
        ..image.clone()
    };
    let mut archive = ScreenshotArchive {
        id: "github:example/repo:42".into(),
        sha256: "archive".into(),
        bytes: 42_000,
        run: None,
        images: vec![image.clone(), earlier_image.clone()],
    };
    store.archive(&archive).await.unwrap();
    store.archive(&archive).await.unwrap();
    assert_eq!(
        store.image("crawl", "done").await.unwrap(),
        Some(ScreenshotReference {
            artifact: archive.id.clone(),
            archive_sha256: archive.sha256.clone(),
            image,
        })
    );
    assert_eq!(
        store.image("crawl", "menu").await.unwrap(),
        Some(ScreenshotReference {
            artifact: archive.id.clone(),
            archive_sha256: archive.sha256.clone(),
            image: earlier_image,
        })
    );
    assert_eq!(store.image("crawl", "start").await.unwrap(), None);
    archive.sha256 = "wrong archive".into();
    assert!(store.archive(&archive).await.is_err());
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
