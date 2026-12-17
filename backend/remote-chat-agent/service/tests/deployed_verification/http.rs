use reqwest::{multipart::{Form, Part}, Client, StatusCode};
use serde_json::Value;
use std::io::{Cursor, Write};
use std::time::Duration;

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

fn client() -> Client {
    Client::builder().timeout(Duration::from_secs(30)).build().unwrap()
}

fn document() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("word/document.xml", r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello E2E Test</w:t></w:r></w:p></w:body></w:document>"#),
        ("_rels/.rels", r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[tokio::test]
#[ignore = "against the deployed service: run by wf test run --lane deployment-verification"]
async fn given_the_deployed_service_when_health_is_requested_then_it_names_its_protocol_and_commit() {
    let response = client().get(format!("{}/health", super::base())).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["wsProtocolVersion"], 1);
    assert!(body["commit"].is_string(), "{body}");
}

#[tokio::test]
#[ignore = "against the deployed service: run by wf test run --lane deployment-verification"]
async fn given_a_docx_when_uploaded_to_the_deployed_service_then_it_extracts_the_paragraph() {
    let file = Part::bytes(document()).file_name("test.docx").mime_str(DOCX).unwrap();
    let response = client().post(format!("{}/api/convert", super::base())).multipart(Form::new().part("file", file)).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.unwrap();
    assert!(body["text"].as_str().is_some_and(|text| text.contains("Hello E2E Test")), "{body}");
}

#[tokio::test]
#[ignore = "against the deployed service: run by wf test run --lane deployment-verification"]
async fn given_multipart_without_a_file_when_submitted_to_the_deployed_service_then_it_returns_bad_request() {
    let response = client().post(format!("{}/api/convert", super::base()))
        .header("Content-Type", "multipart/form-data; boundary=probe")
        .body("--probe--\r\n").send().await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
#[ignore = "against the deployed service: run by wf test run --lane deployment-verification"]
async fn given_plain_text_when_uploaded_to_the_deployed_service_then_it_returns_unsupported_media_type() {
    let file = Part::text("plain text").file_name("test.txt").mime_str("text/plain").unwrap();
    let response = client().post(format!("{}/api/convert", super::base())).multipart(Form::new().part("file", file)).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}
