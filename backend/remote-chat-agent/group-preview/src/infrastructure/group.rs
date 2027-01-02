//! The three groups: `preview` asks the workspace's executor, `preview.sessions` answers from the tabs, and `preview.watch` answers
//! `preview.subscribe` and then pushes each event of the stream until the peer is gone or falls behind the retained tail.
use crate::application::adjust_tab::{AdjustTab, AdjustTabHandler};
use crate::application::ask_dev_server::{AskDevServer, AskDevServerHandler};
use crate::application::close_tabs::{CloseTabs, CloseTabsHandler};
use crate::application::failure::Failure;
use crate::application::follow_tabs::{FollowTabs, FollowTabsHandler};
use crate::application::list_tabs::{ListTabs, ListTabsHandler};
use crate::application::open_tab::{OpenTab, OpenTabHandler};
use crate::application::previews::Previews;
use crate::application::report_tab::{ReportTab, ReportTabHandler};
use crate::application::resize_tab::{ResizeTab, ResizeTabHandler};
use agent_api_preview::sessions::{self as tabs, AdjustParams, CloseParams, ListParams, OpenParams, ReportParams, ResizeParams};
use agent_api_preview::watch::{self, SubscribeParams};
use agent_api_preview::{self as api};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{BrowserPages, Call, Group, Served};
use rca_exec_channel::Executors;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 3] = [Served::service(api::START, &[exec_preview::PREVIEW_START]), Served::service(api::STOP, &[exec_preview::PREVIEW_STOP]), Served::service(api::SERVERS, &[exec_preview::PREVIEW_LIST])];
const SESSIONS_SERVED: [Served; 6] = [Served::service(tabs::OPEN, &[]), Served::service(tabs::REPORT, &[]), Served::service(tabs::RESIZE, &[]), Served::service(tabs::ADJUST, &[]), Served::service(tabs::CLOSE, &[]), Served::service(tabs::LIST, &[])];
const WATCH_SERVED: [Served; 1] = [Served::service(watch::SUBSCRIBE, &[])];

fn value(result: &impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(result).map_err(|e| Failure::new("INTERNAL", e.to_string()))
}

fn respond(id: Value, answer: Result<Value, Failure>) -> Response {
    match answer {
        Ok(result) => Response::result(id, result),
        Err(Failure { code, message }) => Response::error(id, &code, message),
    }
}

pub struct PreviewGroup {
    ask: UseCase<AskDevServer>,
}

impl PreviewGroup {
    pub fn new(executors: Arc<dyn Executors>) -> PreviewGroup {
        PreviewGroup { ask: UseCase::bind(AskDevServerHandler::new(executors)) }
    }
}

#[async_trait]
impl Group for PreviewGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let spec = api::spec_of(call.method).unwrap_or_else(|| unreachable!("{} is not a method of preview", call.method.name()));
        respond(call.id, self.ask.run(AskDevServer { spec, params: call.params.clone() }).await)
    }
}

pub struct PreviewSessionGroup {
    adjust: UseCase<AdjustTab>,
    close: UseCase<CloseTabs>,
    list: UseCase<ListTabs>,
    open: UseCase<OpenTab>,
    report: UseCase<ReportTab>,
    resize: UseCase<ResizeTab>,
}

impl PreviewSessionGroup {
    /// `browser` streams the tabs that run on the server; without one such a tab is refused.
    pub fn new(previews: Arc<Previews>, browser: Option<Arc<dyn BrowserPages>>) -> PreviewSessionGroup {
        PreviewSessionGroup {
            adjust: UseCase::bind(AdjustTabHandler::new(previews.clone())),
            close: UseCase::bind(CloseTabsHandler::new(previews.clone(), browser.clone())),
            list: UseCase::bind(ListTabsHandler::new(previews.clone())),
            open: UseCase::bind(OpenTabHandler::new(previews.clone(), browser)),
            report: UseCase::bind(ReportTabHandler::new(previews.clone())),
            resize: UseCase::bind(ResizeTabHandler::new(previews)),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Failure> {
        let params = call.params;
        match call.method {
            tabs::OPEN => value(&self.open.run(OpenTab(OpenParams::parse(params)?)).await?),
            tabs::REPORT => value(&self.report.run(ReportTab(ReportParams::parse(params)?)).await?),
            tabs::RESIZE => value(&self.resize.run(ResizeTab(ResizeParams::parse(params)?)).await?),
            tabs::ADJUST => value(&self.adjust.run(AdjustTab(AdjustParams::parse(params)?)).await?),
            tabs::CLOSE => value(&self.close.run(CloseTabs(CloseParams::parse(params)?)).await?),
            tabs::LIST => {
                let Ok(listed) = self.list.run(ListTabs(ListParams::parse(params)?)).await;
                value(&listed)
            }
            other => unreachable!("preview.sessions does not serve {}", other.name()),
        }
    }
}

#[async_trait]
impl Group for PreviewSessionGroup {
    fn name(&self) -> GroupName {
        tabs::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SESSIONS_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}

pub struct PreviewWatchGroup {
    follow: UseCase<FollowTabs>,
}

impl PreviewWatchGroup {
    pub fn new(previews: Arc<Previews>) -> PreviewWatchGroup {
        PreviewWatchGroup { follow: UseCase::bind(FollowTabsHandler::new(previews)) }
    }

    async fn subscribe(&self, call: &Call<'_>) -> Result<Value, Failure> {
        let params = SubscribeParams::parse(call.params)?;
        let Ok((opened, changes)) = self.follow.run(FollowTabs { params, sink: call.connection.sink() }).await;
        call.connection.follow(changes.topic, changes.job);
        value(&opened)
    }
}

#[async_trait]
impl Group for PreviewWatchGroup {
    fn name(&self) -> GroupName {
        watch::GROUP
    }

    fn methods(&self) -> &[Served] {
        &WATCH_SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        debug_assert_eq!(call.method, watch::SUBSCRIBE);
        let answer = self.subscribe(&call).await;
        respond(call.id, answer)
    }
}
