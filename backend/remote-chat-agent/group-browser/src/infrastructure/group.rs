use crate::application::use_page::{UsePage, UsePageHandler};
use agent_api_browser as api;
use agent_api_proto::{GroupName, Method, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 9] = [
    Served::service(api::OPEN, &[exec_browser::BROWSER_OPEN]),
    Served::service(api::GOTO, &[exec_browser::BROWSER_GOTO]),
    Served::service(api::HISTORY, &[exec_browser::BROWSER_HISTORY]),
    Served::service(api::EVAL, &[exec_browser::BROWSER_EVAL]),
    Served::service(api::SCREENSHOT, &[exec_browser::BROWSER_SCREENSHOT]),
    Served::service(api::FRAME, &[exec_browser::BROWSER_FRAME]),
    Served::service(api::INPUT, &[exec_browser::BROWSER_INPUT]),
    Served::service(api::CLOSE, &[exec_browser::BROWSER_CLOSE]),
    Served::service(api::PAGES, &[exec_browser::BROWSER_LIST]),
];

pub struct BrowserGroup {
    use_page: UseCase<UsePage>,
}

impl BrowserGroup {
    pub fn new(executors: Arc<dyn Executors>, enabled: bool) -> BrowserGroup {
        BrowserGroup { use_page: UseCase::bind(UsePageHandler::new(executors, enabled)) }
    }

    async fn ask(&self, method: Method, params: Value) -> Result<Value, (String, String)> {
        let spec = api::spec_of(method).unwrap_or_else(|| unreachable!("{} is not a method of browser", method.name()));
        self.use_page.run(UsePage { spec, params }).await
    }
}

#[async_trait]
impl rca_agent_core::BrowserPages for BrowserGroup {
    async fn open_page(&self, workspace: &str, key: &str, url: Option<&str>) -> Result<(), (String, String)> {
        let mut params = serde_json::json!({"workspace":workspace,"key":key});
        if let Some(url) = url { params["url"] = url.into(); }
        self.ask(api::OPEN, params).await.map(|_| ())
    }

    async fn close_page(&self, workspace: &str, key: &str) -> Result<(), (String, String)> {
        self.ask(api::CLOSE, serde_json::json!({"workspace":workspace,"key":key})).await.map(|_| ())
    }
}

#[async_trait]
impl Group for BrowserGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.ask(call.method, call.params.clone()).await {
            Ok(result) => Response::result(call.id, result),
            Err((code, message)) => Response::error(call.id, &code, message),
        }
    }
}
