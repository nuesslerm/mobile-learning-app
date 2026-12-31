//! The `terminal` group: each method is answered with the executor that owns the workspace (`pty_*` actions of `exec-pty`), and the output of a
//! terminal is served from the tail the service keeps. The service holds no shell and no path: a terminal's cwd is placed in its workspace and
//! then confined by the executor.
use crate::application::attach_terminal::{AttachTerminal, AttachTerminalHandler};
use crate::application::clear_terminal::{ClearTerminal, ClearTerminalHandler};
use crate::application::close_terminal::{CloseTerminal, CloseTerminalHandler};
use crate::application::follow_metadata::{FollowMetadata, FollowMetadataHandler};
use crate::application::list_sleeping::{ListSleeping, ListSleepingHandler};
use crate::application::list_terminals::{ListTerminals, ListTerminalsHandler};
use crate::application::open_terminal::{OpenTerminal, OpenTerminalHandler};
use crate::application::ports::{Clock, SleepStore};
use crate::application::read_terminal::{ReadTerminal, ReadTerminalHandler};
use crate::application::refusal::{refuse, Refusal};
use crate::application::rename_terminal::{RenameTerminal, RenameTerminalHandler};
use crate::application::resize_terminal::{ResizeTerminal, ResizeTerminalHandler};
use crate::application::sleep_workspace::{SleepWorkspace, SleepWorkspaceHandler};
use crate::application::sleeps::Sleeps;
use crate::application::terminals::Terminals;
use crate::application::wake_workspace::{WakeWorkspace, WakeWorkspaceHandler};
use crate::application::write_terminal::{WriteTerminal, WriteTerminalHandler};
use agent_api_proto::{GroupName, Response};
use agent_api_terminal::{self as api, AttachParams, OpenParams, RenameParams, ResizeParams, Session, SubscribeParams, WriteParams};
use async_trait::async_trait;
use exec_pty::{PTY_ATTACH, PTY_CLOSE, PTY_LIST, PTY_OPEN, PTY_RESIZE, PTY_WRITE};
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 13] = [
    Served::service(api::OPEN, &[PTY_OPEN, PTY_ATTACH, PTY_LIST]),
    Served::service(api::WRITE, &[PTY_WRITE, PTY_LIST]),
    Served::service(api::RESIZE, &[PTY_RESIZE, PTY_LIST]),
    Served::service(api::CLOSE, &[PTY_CLOSE, PTY_LIST]),
    Served::service(api::CLEAR, &[PTY_WRITE, PTY_LIST]),
    Served::service(api::LIST, &[PTY_LIST, PTY_ATTACH]),
    Served::service(api::RENAME, &[PTY_LIST]),
    Served::service(api::ATTACH, &[PTY_ATTACH, PTY_LIST]),
    Served::service(api::SUBSCRIBE, &[PTY_LIST, PTY_ATTACH]),
    Served::service(api::READ, &[PTY_LIST, PTY_ATTACH]),
    Served::service(api::SLEEP, &[PTY_LIST, PTY_CLOSE]),
    Served::service(api::WAKE, &[PTY_LIST, PTY_OPEN, PTY_ATTACH]),
    Served::service(api::SLEEPING, &[]),
];

fn value(result: &impl Serialize) -> Result<Value, Refusal> {
    serde_json::to_value(result).map_err(|e| refuse("INTERNAL", e.to_string()))
}

pub struct TerminalGroup {
    attach: UseCase<AttachTerminal>,
    clear: UseCase<ClearTerminal>,
    close: UseCase<CloseTerminal>,
    follow_metadata: UseCase<FollowMetadata>,
    list: UseCase<ListTerminals>,
    list_sleeping: UseCase<ListSleeping>,
    open: UseCase<OpenTerminal>,
    read: UseCase<ReadTerminal>,
    rename: UseCase<RenameTerminal>,
    resize: UseCase<ResizeTerminal>,
    sleep: UseCase<SleepWorkspace>,
    wake: UseCase<WakeWorkspace>,
    write: UseCase<WriteTerminal>,
}

impl TerminalGroup {
    /// `sleeps` keeps the sleeping workspaces: `MemorySleep` for the life of the process, a file to outlive it.
    pub fn new(executors: Arc<dyn Executors>, clock: Arc<dyn Clock>, sleeps: Arc<dyn SleepStore>) -> TerminalGroup {
        let terminals = Arc::new(Terminals::new(executors, clock));
        let sleeps = Arc::new(Sleeps::new(sleeps));
        TerminalGroup {
            attach: UseCase::bind(AttachTerminalHandler::new(terminals.clone())),
            clear: UseCase::bind(ClearTerminalHandler::new(terminals.clone())),
            close: UseCase::bind(CloseTerminalHandler::new(terminals.clone())),
            follow_metadata: UseCase::bind(FollowMetadataHandler::new(terminals.clone())),
            list: UseCase::bind(ListTerminalsHandler::new(terminals.clone())),
            list_sleeping: UseCase::bind(ListSleepingHandler::new(sleeps.clone())),
            open: UseCase::bind(OpenTerminalHandler::new(terminals.clone())),
            read: UseCase::bind(ReadTerminalHandler::new(terminals.clone())),
            rename: UseCase::bind(RenameTerminalHandler::new(terminals.clone())),
            resize: UseCase::bind(ResizeTerminalHandler::new(terminals.clone())),
            sleep: UseCase::bind(SleepWorkspaceHandler::new(terminals.clone(), sleeps.clone())),
            wake: UseCase::bind(WakeWorkspaceHandler::new(terminals.clone(), sleeps)),
            write: UseCase::bind(WriteTerminalHandler::new(terminals)),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refusal> {
        let params = call.params;
        match call.method {
            api::OPEN => value(&self.open.run(OpenTerminal(OpenParams::parse(params)?)).await?),
            api::WRITE => value(&self.write.run(WriteTerminal(WriteParams::parse(params)?)).await?),
            api::RESIZE => value(&self.resize.run(ResizeTerminal(ResizeParams::parse(params)?)).await?),
            api::CLOSE => value(&self.close.run(CloseTerminal(Session::parse(params)?)).await?),
            api::CLEAR => value(&self.clear.run(ClearTerminal(Session::parse(params)?)).await?),
            api::LIST => value(&self.list.run(ListTerminals { workspace: api::workspace_param(params)? }).await?),
            api::RENAME => value(&self.rename.run(RenameTerminal(RenameParams::parse(params)?)).await?),
            api::ATTACH => {
                let (answer, output) = self.attach.run(AttachTerminal { params: AttachParams::parse(params)?, sink: call.connection.sink() }).await?;
                call.connection.follow(output.topic, output.job);
                value(&answer)
            }
            api::READ => value(&self.read.run(ReadTerminal(AttachParams::parse(params)?)).await?),
            api::SUBSCRIBE => {
                let (answer, changes) = self.follow_metadata.run(FollowMetadata { params: SubscribeParams::parse(params)?, sink: call.connection.sink() }).await?;
                call.connection.follow(changes.topic, changes.job);
                value(&answer)
            }
            api::SLEEP => value(&self.sleep.run(SleepWorkspace { workspace: api::workspace_param(params)? }).await?),
            api::WAKE => value(&self.wake.run(WakeWorkspace { workspace: api::workspace_param(params)? }).await?),
            api::SLEEPING => value(&self.list_sleeping.run(ListSleeping { only: api::optional_workspace(params)? }).await?),
            other => unreachable!("{} is not a method of terminal", other.name()),
        }
    }
}

#[async_trait]
impl Group for TerminalGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.answer(&call).await {
            Ok(result) => Response::result(call.id, result),
            Err(Refusal(code, message)) => Response::error(call.id, &code, message),
        }
    }
}
