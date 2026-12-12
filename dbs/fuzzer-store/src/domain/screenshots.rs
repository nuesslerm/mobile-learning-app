use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotArchive {
    pub id: String,
    pub sha256: String,
    pub bytes: u32,
    pub run: Option<String>,
    pub images: Vec<ScreenshotMember>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotMember {
    pub source: String,
    pub member: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub source_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotReference {
    pub artifact: String,
    pub archive_sha256: String,
    pub image: ScreenshotMember,
}
