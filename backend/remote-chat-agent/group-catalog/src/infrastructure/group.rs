use crate::application::detect_agents::{DetectAgents, DetectAgentsHandler};
use crate::application::list_commands::{ListCommands, ListCommandsHandler};
use crate::application::list_models::{ListModels, ListModelsHandler};
use crate::application::list_sessions::{ListSessions, ListSessionsHandler};
use crate::application::list_skills::{ListSkills, ListSkillsHandler};
use crate::application::ports::{Clock, Refusal, Speech};
use crate::application::show_speech::{ShowSpeech, ShowSpeechHandler};
use crate::application::transcribe::{Transcribe, TranscribeHandler};
use agent_api_catalog::{self as api, CommandsParams, DetectParams, ModelsParams, SessionsParams, SkillsParams, SpeechStatusParams, SpeechTranscribeParams};
use agent_api_proto::{code, GroupName, Response};
use async_trait::async_trait;
use rca_agent_core::{Call, Group, Served};
use rca_exec_channel::Executors;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use use_case::UseCase;

pub const SERVED: [Served; 7] = [Served::service(api::MODELS_LIST, &[]), Served::service(api::AGENTS_DETECT, &[exec_proc::CLI_DETECT]), Served::service(api::SKILLS_LIST, &[exec_fs::SKILL_SCAN]), Served::service(api::COMMANDS_LIST, &[exec_fs::SKILL_SCAN]), Served::service(api::SESSIONS_LIST, &[exec_fs::SESSION_SCAN]), Served::service(api::SPEECH_STATUS, &[]), Served::service(api::SPEECH_TRANSCRIBE, &[])];

pub struct CatalogGroup {
    detect_agents: UseCase<DetectAgents>,
    list_commands: UseCase<ListCommands>,
    list_models: UseCase<ListModels>,
    list_sessions: UseCase<ListSessions>,
    list_skills: UseCase<ListSkills>,
    show_speech: UseCase<ShowSpeech>,
    transcribe: UseCase<Transcribe>,
}

impl CatalogGroup {
    pub fn new(executors: Arc<dyn Executors>, clock: Arc<dyn Clock>, speech: Arc<dyn Speech>, opencode_models: Option<&str>) -> CatalogGroup {
        CatalogGroup {
            detect_agents: UseCase::bind(DetectAgentsHandler::new(executors.clone(), clock.clone())),
            list_commands: UseCase::bind(ListCommandsHandler::new(executors.clone())),
            list_models: UseCase::bind(ListModelsHandler::new(opencode_models)),
            list_sessions: UseCase::bind(ListSessionsHandler::new(executors.clone())),
            list_skills: UseCase::bind(ListSkillsHandler::new(executors)),
            show_speech: UseCase::bind(ShowSpeechHandler::new(speech.clone())),
            transcribe: UseCase::bind(TranscribeHandler::new(clock, speech)),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Result<Value, Refusal> {
        let params = call.params;
        match call.method.name() {
            "models.list" => value(self.list_models.run(ListModels(ModelsParams::parse(params).map_err(invalid)?)).await),
            "agents.detect" => value(self.detect_agents.run(DetectAgents(DetectParams::parse(params).map_err(invalid)?)).await),
            "skills.list" => value(self.list_skills.run(ListSkills(SkillsParams::parse(params).map_err(invalid)?)).await),
            "commands.list" => value(self.list_commands.run(ListCommands(CommandsParams::parse(params).map_err(invalid)?)).await),
            "sessions.list" => value(self.list_sessions.run(ListSessions(SessionsParams::parse(params).map_err(invalid)?)).await),
            "speech.status" => {
                SpeechStatusParams::parse(params).map_err(invalid)?;
                value(self.show_speech.run(ShowSpeech).await)
            }
            "speech.transcribe" => value(self.transcribe.run(Transcribe(SpeechTranscribeParams::parse(params).map_err(invalid)?)).await),
            other => unreachable!("{other} is no method of catalog (SERVED)"),
        }
    }
}

fn invalid(e: agent_api_proto::ParamError) -> Refusal {
    Refusal::new(code::INVALID_PARAMS, e.0)
}

fn value<T: Serialize, E: Into<Refusal>>(result: Result<T, E>) -> Result<Value, Refusal> {
    result.map_err(Into::into).map(|r| serde_json::to_value(r).expect("a result serializes"))
}

#[async_trait]
impl Group for CatalogGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        match self.answer(&call).await {
            Ok(result) => Response::result(call.id, result),
            Err(Refusal { code, message }) => Response::error(call.id, &code, message),
        }
    }
}
