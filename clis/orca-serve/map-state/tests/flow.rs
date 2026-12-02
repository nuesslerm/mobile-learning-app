//! The settings, quick-command and UI rows through the `Host` dispatcher with rca's state doubled: each change is read back by the row that reads it,
//! and by a second connection of the same rca (what a restart of the server finds).
use orca_core::testing::{RevocablePrincipals, ScriptedAgent};
use orca_core::AgentApi as _;
use orca_core::{Connection, Host, HostInfo, ServiceStatus};
use orca_map_state::StateArea;
use serde_json::{json, Value};
use std::sync::Arc;

struct Rig {
    agent: Arc<ScriptedAgent>,
    conn: Connection,
    n: u32,
}

fn connect(agent: &Arc<ScriptedAgent>) -> Connection {
    let host = Host::new("rt".into(), vec![Box::new(StateArea)], agent.clone(), Arc::new(RevocablePrincipals::default()), HostInfo { platform: "linux".into(), machine_name: "m".into(), app_version: "0".into() }).unwrap();
    host.connection("dev", "tok", vec![])
}

impl Rig {
    fn new() -> Rig {
        let agent = Arc::new(ScriptedAgent::serving(ServiceStatus { protocol: 1, version: "v".into(), commit: "c".into(), groups: vec![] }));
        Rig { conn: connect(&agent), agent, n: 0 }
    }

    /// A phone on a new server process over the same rca.
    fn after_restart(&self) -> Rig {
        Rig { conn: connect(&self.agent), agent: self.agent.clone(), n: 0 }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.n += 1;
        let frame = json!({"id": format!("r{}", self.n), "method": method, "params": params}).to_string();
        serde_json::from_str(&self.conn.on_message(&frame)[0]).unwrap()
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        let r = self.call(method, params);
        assert_eq!(r["ok"], true, "{method}: {r}");
        r["result"].clone()
    }

    fn err(&mut self, method: &str, params: Value) -> (String, String) {
        let r = self.call(method, params);
        assert_eq!(r["ok"], false, "{method} should be refused: {r}");
        (r["error"]["code"].as_str().unwrap().to_string(), r["error"]["message"].as_str().unwrap().to_string())
    }

    fn writes(&self) -> usize {
        self.agent.requests().iter().filter(|(m, _)| m == "state.set").count()
    }
}

fn defaults(key: &str) -> serde_json::Map<String, Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/infrastructure/defaults.json");
    let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    all[key].as_object().unwrap().clone()
}

fn over_defaults(key: &str, set: Value) -> Value {
    let mut all = defaults(key);
    all.extend(set.as_object().unwrap().clone());
    Value::Object(all)
}

fn labels(result: &Value) -> Vec<String> {
    result["terminalQuickCommands"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn given_no_setting_kept_when_the_phone_reads_and_updates_settings_then_the_patch_is_merged_and_a_restarted_server_reads_it_back() {
    // Given nothing kept
    let mut rig = Rig::new();
    // When the phone reads, sets one setting, and sets another in a second patch
    let empty = rig.ok("settings.get", json!({}));
    rig.ok("settings.update", json!({"compactWorktreeCards": true}));
    let merged = rig.ok("settings.update", json!({"defaultTaskViewPreset": "prs", "defaultRepoSelection": ["r1"]}));
    // Then the first read answers the host's defaults, and the second patch kept the first one's setting over them
    assert_eq!(empty, json!({"settings": defaults("settings")}));
    assert_eq!(merged["settings"], over_defaults("settings", json!({"compactWorktreeCards": true, "defaultTaskViewPreset": "prs", "defaultRepoSelection": ["r1"]})));
    // And a server started afterwards reads both
    assert_eq!(rig.after_restart().ok("settings.get", json!({}))["settings"], merged["settings"]);
}

#[test]
fn given_a_machine_name_with_spaces_when_the_phone_renames_the_host_then_it_is_kept_trimmed_and_read_back_after_a_restart() {
    // Given nothing kept
    let mut rig = Rig::new();
    // When the phone renames the host with a name padded by spaces
    let renamed = rig.ok("settings.update", json!({"machineName": "  Studio  "}));
    // Then the answer holds the trimmed name over the defaults, and a server started afterwards reads it
    assert_eq!(renamed["settings"], over_defaults("settings", json!({"machineName": "Studio"})));
    assert_eq!(rig.after_restart().ok("settings.get", json!({}))["settings"]["machineName"], json!("Studio"));
}

#[test]
fn given_settings_the_schema_refuses_when_updated_then_each_is_refused_and_nothing_is_kept() {
    let mut rig = Rig::new();
    for (patch, says) in [
        (json!({"noSuchSetting": 1}), "Unknown setting: noSuchSetting"),
        (json!({"compactWorktreeCards": "yes"}), "Invalid value for setting compactWorktreeCards"),
        (json!({"defaultTaskViewPreset": "everything"}), "Invalid value for setting defaultTaskViewPreset"),
        (json!({"defaultRepoSelection": [1]}), "Invalid value for setting defaultRepoSelection"),
        (json!({"compactWorktreeCards": true, "machineName": 7}), "Invalid value for setting machineName"),
        (json!({"machineName": "a".repeat(256)}), "Invalid value for setting machineName"),
        (json!("a string"), "takes an object"),
    ] {
        // When the phone sends the patch, Then it is refused as an invalid argument saying why, and the valid part of it was not kept either
        let (code, message) = rig.err("settings.update", patch.clone());
        assert_eq!(code, "invalid_argument", "{patch}");
        assert!(message.contains(says), "{patch}: {message}");
    }
    assert_eq!(rig.ok("settings.get", json!({}))["settings"], Value::Object(defaults("settings")));
    assert_eq!(rig.writes(), 0);
}

#[test]
fn given_quick_commands_when_upserted_replaced_and_deleted_then_the_list_follows_one_command_at_a_time_in_the_form_orca_keeps_them() {
    let mut rig = Rig::new();
    // When two commands are added, one with surrounding blanks and no scope, one for an agent in a repo
    rig.ok("settings.updateTerminalQuickCommands", json!({"mutation": {"type": "upsert", "command": {"id": " build ", "label": " Build ", "command": "cargo build  \n", "appendEnter": true}}}));
    let added = rig.ok("settings.updateTerminalQuickCommands", json!({"mutation": {"type": "upsert", "command": {"id": "fix", "label": "Fix", "action": "agent-prompt", "agent": "claude", "prompt": "fix it\n", "scope": {"type": "repo", "repoId": " r1 "}}}}));
    // Then they are kept trimmed, with a global scope where none was named
    assert_eq!(added["terminalQuickCommands"][0], json!({"id": "build", "label": "Build", "scope": {"type": "global"}, "action": "terminal-command", "command": "cargo build", "appendEnter": true}));
    assert_eq!(added["terminalQuickCommands"][1], json!({"id": "fix", "label": "Fix", "scope": {"type": "repo", "repoId": "r1"}, "action": "agent-prompt", "agent": "claude", "prompt": "fix it"}));
    // When the first is edited by its id and the second deleted
    rig.ok("settings.updateTerminalQuickCommands", json!({"mutation": {"type": "upsert", "command": {"id": "build", "label": "Build all", "command": "cargo build --all", "appendEnter": false}}}));
    let left = rig.ok("settings.updateTerminalQuickCommands", json!({"mutation": {"type": "delete", "id": "fix"}}));
    // Then one command is left, with the edit, and a restarted server reads the same list
    assert_eq!((labels(&left), left["terminalQuickCommands"][0]["label"].clone(), left["terminalQuickCommands"][0]["appendEnter"].clone()), (vec!["build".to_string()], json!("Build all"), json!(false)));
    assert_eq!(rig.after_restart().ok("settings.getTerminalQuickCommands", json!({})), left);
}

#[test]
fn given_a_quick_command_that_is_malformed_when_it_is_upserted_then_it_is_refused_and_the_list_is_unchanged() {
    let mut rig = Rig::new();
    rig.ok("settings.updateTerminalQuickCommands", json!({"mutation": {"type": "upsert", "command": {"id": "a", "label": "A", "command": "ls", "appendEnter": true}}}));
    for (mutation, says) in [
        (json!({"type": "upsert", "command": {"id": "", "label": "x", "command": "ls", "appendEnter": true}}), "id is 1 to 80"),
        (json!({"type": "upsert", "command": {"id": "b", "label": "x", "command": "ls"}}), "appendEnter must be a boolean"),
        (json!({"type": "upsert", "command": {"id": "b", "label": "x", "action": "agent-prompt", "prompt": "p"}}), "agent must be a string"),
        (json!({"type": "upsert", "command": {"id": "b", "label": "x", "command": "ls", "appendEnter": true, "scope": {"type": "repo"}}}), "scope is global or a repo"),
        (json!({"type": "upsert", "command": {"id": "b", "label": "x", "action": "other", "command": "ls", "appendEnter": true}}), "action is terminal-command or agent-prompt"),
        (json!({"type": "delete", "id": ""}), "Missing quick command id"),
        (json!({"type": "rename"}), "an upsert or a delete"),
    ] {
        // When the phone sends it, Then it is refused as an invalid argument saying why
        let (code, message) = rig.err("settings.updateTerminalQuickCommands", json!({"mutation": mutation.clone()}));
        assert_eq!(code, "invalid_argument", "{mutation}");
        assert!(message.contains(says), "{mutation}: {message}");
    }
    assert_eq!(labels(&rig.ok("settings.getTerminalQuickCommands", json!({}))), ["a"]);
}

#[test]
fn given_ui_values_when_set_in_parts_then_each_part_is_merged_and_read_back_by_ui_get_and_a_restarted_server() {
    let mut rig = Rig::new();
    // When the phone reads, sets the sidebar width, then the sort order
    let empty = rig.ok("ui.get", json!({}));
    rig.ok("ui.set", json!({"sidebarWidth": 320}));
    let set = rig.ok("ui.set", json!({"sortBy": "recent"}));
    // Then the first read answers the host's defaults, and the second set kept the first one over them
    assert_eq!(empty, json!({"ui": defaults("ui")}));
    assert_eq!(set["ui"], over_defaults("ui", json!({"sidebarWidth": 320, "sortBy": "recent"})));
    assert_eq!(rig.after_restart().ok("ui.get", json!({})), set);
    // And a value that is not an object is refused without a write
    let writes = rig.writes();
    assert_eq!(rig.err("ui.set", json!([1])).0, "invalid_argument");
    assert_eq!(rig.writes(), writes);
}

#[test]
fn given_a_kept_value_of_the_wrong_shape_when_it_is_read_then_the_call_is_refused_not_answered_as_empty() {
    // Given rca holding a list where the UI object belongs, and an object where the quick commands list belongs
    let mut rig = Rig::new();
    rig.agent.set_state("orca", "ui", json!([1]));
    rig.agent.set_state("orca", "terminalQuickCommands", json!({"a": 1}));
    // When the phone reads either, or updates over them
    // Then each is refused saying what is wrong
    for (method, params, says) in [("ui.get", json!({}), "not an object"), ("ui.set", json!({"sidebarWidth": 1}), "not an object"), ("settings.getTerminalQuickCommands", json!({}), "not a list")] {
        let (code, message) = rig.err(method, params);
        assert_eq!(code, "runtime_error", "{method}");
        assert!(message.contains(says), "{method}: {message}");
    }
    assert_eq!(rig.writes(), 0);
}

#[test]
fn given_the_orca_pin_when_the_kept_copy_of_its_defaults_is_checked_then_it_is_the_copy_taken_at_that_pin() {
    use sha2::{Digest, Sha256};
    // Given the pin the conformance tooling reads, and the provenance recorded beside the copy of the pinned host's defaults
    let dir = env!("CARGO_MANIFEST_DIR");
    let read = |path: String| serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap();
    let pin = read(format!("{dir}/../../../tooling/orca-conformance/orca-pin.json"));
    let provenance = read(format!("{dir}/src/infrastructure/defaults.provenance.json"));
    let digest = format!("{:x}", Sha256::digest(std::fs::read(format!("{dir}/src/infrastructure/defaults.json")).unwrap()));
    // When the copy is compared with them
    // Then it was taken at the pinned commit and has not been edited since: after a pin move, copy the defaults from the new tree and record its commit and digest
    assert_eq!(provenance["orcaCommit"], pin["commit"], "the Orca pin moved: src/defaults.json was copied at another commit");
    assert_eq!(provenance["orcaVersion"], pin["version"]);
    assert_eq!(provenance["defaultsSha256"], json!(digest), "src/defaults.json differs from the copy recorded in src/defaults.provenance.json");
}

#[test]
fn given_ui_values_of_the_wrong_kind_or_unknown_when_set_then_the_wrong_kind_is_dropped_and_an_unknown_key_refuses_the_call() {
    let mut rig = Rig::new();
    // When a wrong-typed value, an unknown tour id and a pairing-local key come with a good one, and params are null
    let set = rig.ok("ui.set", json!({"lastActiveRepoId": 7, "contextualToursSeenIds": ["nope", "tasks"], "sidebarOpen": true, "sidebarWidth": 320}));
    let null = rig.ok("ui.set", Value::Null);
    // Then only the good value and the known tour id are kept, the local key is never answered, and null params answer the state
    assert_eq!(set["ui"], over_defaults("ui", json!({"contextualToursSeenIds": ["tasks"], "sidebarWidth": 320})));
    assert_eq!(null, set);
    // And an unknown key refuses the call without a write
    let writes = rig.writes();
    let (code, message) = rig.err("ui.set", json!({"nope": 1}));
    assert_eq!((code.as_str(), message.as_str()), ("invalid_argument", "Unrecognized key: \"nope\""));
    assert_eq!(rig.writes(), writes);
}

#[test]
fn given_ui_values_outside_their_range_when_set_then_each_is_normalised_as_orca_does() {
    let mut rig = Rig::new();
    // When widths, the board opacity, host ids, workspace statuses and card properties are set out of range
    let set = rig.ok(
        "ui.set",
        json!({"combinedDiffFileTreeWidth": 0, "markdownTocPanelWidth": 9000, "workspaceBoardOpacity": 0, "workspaceBoardColumnWidth": 10, "visibleWorkspaceHostIds": ["a", "ssh:x", "ssh:x"],
               "workspaceStatuses": [{"id": "A b", "label": "  Hello   world "}, {"id": "A b", "label": "x", "color": "rose", "icon": "flag"}], "worktreeCardProperties": ["host", "ci"], "featureTipsSeenIds": ["orca-cli", "x"]}),
    );
    // Then the clamps, the host list, the unique ids and the fixed card pair show in the answer; the tips list with an unknown id is dropped whole
    let ui = &set["ui"];
    assert_eq!((&ui["combinedDiffFileTreeWidth"], &ui["markdownTocPanelWidth"], &ui["workspaceBoardOpacity"], &ui["workspaceBoardColumnWidth"]), (&json!(200), &json!(600), &json!(0.2), &json!(220)));
    assert_eq!((&ui["visibleWorkspaceHostIds"], &ui["workspaceHostScope"]), (&json!(["ssh:x"]), &json!("ssh:x")));
    assert_eq!(
        ui["workspaceStatuses"],
        json!([{"id": "a-b", "label": "Hello world", "color": "neutral", "icon": "circle-dot"}, {"id": "x", "label": "x", "color": "rose", "icon": "flag"}])
    );
    assert_eq!(ui["worktreeCardProperties"], json!(["status", "unread", "ci", "host"]));
    assert_eq!(ui["featureTipsSeenIds"], json!([]));
}

#[test]
fn given_model_picks_when_applied_then_the_model_is_the_agents_default_with_its_options_kept_per_model_and_bad_input_is_refused_as_the_host_words_it() {
    // Given a fresh host
    let mut rig = Rig::new();
    // When two picks are applied for claude: an effort on opus, then the model sonnet that is not adopted as the default
    let first = rig.ok("settings.mutateNativeChatSessionOptions", json!({"type": "apply-picks", "agent": "claude", "picks": [{"modelId": "opus", "optionId": "effort", "value": "high"}]}));
    rig.ok("settings.mutateNativeChatSessionOptions", json!({"type": "apply-picks", "agent": "claude", "picks": [{"modelId": "sonnet", "optionId": "effort", "value": "low", "adoptModelAsLaunchDefault": false}]}));
    // Then the answer is ok, and the settings keep opus as the default with both models' values
    assert_eq!(first, json!({"ok": true}));
    let kept = rig.ok("settings.get", json!({}))["settings"]["nativeChatSessionOptions"].clone();
    assert_eq!(kept, json!({"claude": {"model": "opus", "valuesByModel": {"opus": {"effort": "high"}, "sonnet": {"effort": "low"}}}}));
    // And a restarted server reads the same, a clear is a no-op, and unknown agents and shapes are refused
    assert_eq!(rig.after_restart().ok("settings.get", json!({}))["settings"]["nativeChatSessionOptions"], kept);
    let writes = rig.writes();
    assert_eq!(rig.ok("settings.mutateNativeChatSessionOptions", json!({"type": "clear-model-if-missing", "agent": "claude", "availableModelIds": ["x"]})), json!({"ok": true}));
    assert_eq!(rig.writes(), writes);
    let apply = |agent: &str| json!({"type": "apply-picks", "agent": agent, "picks": [{"modelId": "a", "optionId": "model", "value": "a"}]});
    assert_eq!(rig.err("settings.mutateNativeChatSessionOptions", apply("a")), ("invalid_argument".to_string(), "Unknown agent".to_string()));
    assert_eq!(rig.err("settings.mutateNativeChatSessionOptions", json!({"type": "apply-picks"})).1, "Invalid input: expected string, received undefined");
    assert_eq!(rig.err("settings.mutateNativeChatSessionOptions", json!({})).1, "Invalid discriminator value. Expected 'apply-picks' | 'clear-model-if-missing'");
    assert_eq!(rig.err("settings.mutateNativeChatSessionOptions", Value::Null).1, "Invalid discriminator value. Expected 'apply-picks' | 'clear-model-if-missing'");
    assert_eq!(rig.err("settings.mutateNativeChatSessionOptions", json!("wrong")).1, "Invalid input: expected object, received string");
}

#[test]
fn given_two_phones_changing_settings_at_once_when_both_read_the_kept_settings_first_then_both_changes_are_kept() {
    // Given two connections of one host whose reads of the kept settings overlap
    let scripted = Arc::new(ScriptedAgent::serving(ServiceStatus { protocol: 1, version: "v".into(), commit: "c".into(), groups: vec![] }));
    let agent: Arc<dyn orca_core::AgentApi> = Arc::new(orca_core::testing::OverlappingReads::over(scripted.clone(), std::time::Duration::from_millis(300)));
    let host = Host::new("rt".into(), vec![Box::new(StateArea)], agent, Arc::new(RevocablePrincipals::default()), HostInfo { platform: "linux".into(), machine_name: "m".into(), app_version: "0".into() }).unwrap();
    // When each phone changes a different setting at the same moment
    let phones: Vec<_> = [json!({"compactWorktreeCards": true}), json!({"defaultTaskViewPreset": "prs"})]
        .into_iter()
        .map(|patch| {
            let mut conn = host.connection("dev", "tok", vec![]);
            std::thread::spawn(move || serde_json::from_str::<Value>(&conn.on_message(&json!({"id": "r1", "method": "settings.update", "params": patch}).to_string())[0]).unwrap())
        })
        .collect();
    for phone in phones {
        assert_eq!(phone.join().unwrap()["ok"], true);
    }
    // Then the kept settings hold both
    let kept = scripted.state_get("orca", "settings").unwrap().unwrap();
    assert_eq!((kept["compactWorktreeCards"].clone(), kept["defaultTaskViewPreset"].clone()), (json!(true), json!("prs")));
}

#[test]
fn a_native_ui_edit_reapplies_its_fields_after_another_client_collapses_a_group() {
    // Given an RCA host on which the Expo client wins the first conditional write
    let mut rig = Rig::new();
    let intervening = json!({"collapsedGroups":["pinned"],"sortBy":"recent"});
    let previous = intervening.clone();
    let calls = std::sync::atomic::AtomicUsize::new(0);
    rig.agent.reply("state.compareAndSet", move |p| {
        if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            assert!(p["expected"].is_null());
            return Ok(json!({"applied":false,"value":previous}));
        }
        assert_eq!(p["expected"], previous);
        assert_eq!(p["value"]["collapsedGroups"], json!(["pinned"]));
        assert_eq!(p["value"]["sortBy"], "name");
        Ok(json!({"applied":true}))
    });
    // When Orca sorts workspaces by name, then its full UI reply still contains the other client's fold
    let mut expected = rig.ok("ui.get", json!({}));
    expected["ui"]["sortBy"] = json!("name");
    expected["ui"]["collapsedGroups"] = intervening["collapsedGroups"].clone();
    assert_eq!(rig.ok("ui.set", json!({"sortBy":"name"})), expected);
}
