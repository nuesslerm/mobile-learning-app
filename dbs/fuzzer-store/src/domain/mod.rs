mod screenshots;
pub use screenshots::{ScreenshotArchive, ScreenshotMember, ScreenshotReference};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlIdentity {
    pub id: String,
    pub fixture: String,
    pub platform: String,
    pub build: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlSnapshot {
    pub fingerprint: String,
    pub identity: String,
    pub observation: Option<String>,
    pub screenshot: Option<String>,
    pub screenshot_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub enum InteractionStatus {
    Pending,
    Occluded,
    Blocked,
    Verified,
}

impl InteractionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Occluded => "occluded",
            Self::Blocked => "blocked",
            Self::Verified => "verified",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlInteraction {
    pub screen: String,
    pub action: String,
    pub definition: String,
    pub status: InteractionStatus,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlStep {
    pub source: String,
    pub action: String,
    pub destination: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlTransition {
    pub step: CrawlStep,
    pub evidence: String,
    pub before_screenshot: Option<String>,
    pub after_screenshot: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlPath {
    pub id: String,
    pub kind: String,
    pub name: Option<String>,
    pub destination: String,
    pub completion: Option<String>,
    pub steps: Vec<CrawlStep>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlRecording {
    pub file: String,
    pub bundle: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlRun {
    pub id: String,
    pub kind: String,
    pub verdict: String,
    pub duration_ms: Option<u32>,
    pub report: String,
    pub recordings: Vec<CrawlRecording>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlObservation {
    pub digest: String,
    pub hierarchy: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrawlDisposition {
    pub crawl: String,
    pub screen: String,
    pub action: String,
    pub observation: String,
    pub reason: String,
    pub evidence: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CrawlDocument {
    pub identity: CrawlIdentity,
    pub start: Option<String>,
    pub graph: String,
    pub snapshots: Vec<CrawlSnapshot>,
    pub interactions: Vec<CrawlInteraction>,
    pub transitions: Vec<CrawlTransition>,
    pub paths: Vec<CrawlPath>,
    pub observations: Vec<CrawlObservation>,
}

impl CrawlPath {
    pub fn reaches_destination_from(&self, start: &str) -> bool {
        let mut current = start;
        for step in &self.steps {
            if step.source != current {
                return false;
            }
            current = &step.destination;
        }
        current == self.destination
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_disconnected_path_when_checked_then_it_cannot_reach_its_destination() {
        let path = CrawlPath {
            id: "route".into(),
            kind: "journey".into(),
            name: None,
            destination: "done".into(),
            completion: None,
            steps: vec![CrawlStep {
                source: "elsewhere".into(),
                action: "tap".into(),
                destination: "done".into(),
            }],
        };
        assert!(!path.reaches_destination_from("start"));
        assert!(path.reaches_destination_from("elsewhere"));
    }
}
