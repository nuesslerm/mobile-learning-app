use crate::domain::{
    CrawlDisposition, CrawlDocument, CrawlPath, CrawlRun, ScreenshotArchive, ScreenshotReference,
};

#[async_trait::async_trait]
pub trait FuzzerStore: Send + Sync {
    async fn graph(&self, crawl: &str) -> Result<Option<String>, String>;
    async fn save_dispositions(&self, dispositions: &[CrawlDisposition]) -> Result<(), String>;
    async fn dispositions(&self, crawl: &str) -> Result<Vec<CrawlDisposition>, String>;
    async fn save(&self, document: &CrawlDocument, import: Option<&str>) -> Result<bool, String>;
    async fn archive(&self, archive: &ScreenshotArchive) -> Result<(), String>;
    async fn image(
        &self,
        crawl: &str,
        fingerprint: &str,
    ) -> Result<Option<ScreenshotReference>, String>;
    async fn run(&self, crawl: &str, run: &CrawlRun) -> Result<(), String>;
    async fn journey(&self, crawl: &str, name: &str) -> Result<Vec<CrawlPath>, String>;
}

pub(crate) fn validate_document(document: &CrawlDocument) -> Result<(), String> {
    for path in &document.paths {
        if !document
            .start
            .as_deref()
            .is_some_and(|start| path.reaches_destination_from(start))
        {
            return Err(format!(
                "Path {} does not connect the crawl start to its recorded destination",
                path.id
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::CrawlIdentity;

    #[test]
    fn given_a_saved_root_journey_when_imported_then_an_empty_route_is_valid() {
        let document = CrawlDocument {
            identity: CrawlIdentity {
                id: "crawl".into(),
                fixture: "settings".into(),
                platform: "browser".into(),
                build: "build".into(),
            },
            start: Some("home".into()),
            graph: "{}".into(),
            snapshots: Vec::new(),
            interactions: Vec::new(),
            transitions: Vec::new(),
            paths: vec![CrawlPath {
                id: "route".into(),
                kind: "journey".into(),
                name: Some("Already home".into()),
                destination: "home".into(),
                completion: None,
                steps: Vec::new(),
            }],
            observations: Vec::new(),
        };
        assert!(validate_document(&document).is_ok());
    }
}
