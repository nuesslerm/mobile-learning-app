//! The server's settings: device state (the agent API's `state` group keeps them under the `t3` scope), so a restart keeps them.
use crate::application::core::Core;
use crate::application::failure::QueryFailure;
use crate::application::ports::{AgentError, Op};
use serde_json::{Map, Value, json};
use t3_contracts::wire;
use use_case::blocking::{Handler, Message};

const SETTINGS_SCOPE: &str = "t3";

const SETTINGS_KEY: &str = "server.settings";

fn settings_error(path: &str, operation: &str, detail: &str) -> QueryFailure {
    QueryFailure::Error(json!({"_tag": "ServerSettingsError", "settingsPath": path, "operation": operation, "cause": detail}))
}

fn deep_merge(into: &mut Value, patch: &Value) {
    match (into.as_object_mut(), patch.as_object()) {
        (Some(into), Some(patch)) => {
            for (key, value) in patch {
                deep_merge(into.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        _ => *into = patch.clone(),
    }
}

/// Patch keys T3 accepts that the defaults template has no key of: `defaultThreadEnvMode` is kept like a setting, the others are operations on the model lists.
const EXTRA_SETTING_KEYS: [&str; 1] = ["defaultThreadEnvMode"];

const MODEL_OPERATIONS: [&str; 4] = ["setModelFavorites", "setModelsHidden", "setProviderModelOrder", "migrateModelPreferences"];

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value.get(key).and_then(Value::as_str).filter(|t| !t.is_empty()).ok_or_else(|| format!("{key} must be a non-empty string"))
}

fn list_of<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, String> {
    value.as_array().ok_or_else(|| format!("{what} must be a list"))
}

/// The preferences of one provider with both lists present.
fn provider_preferences<'a>(all: &'a mut Map<String, Value>, provider: &str) -> &'a mut Map<String, Value> {
    let entry = all.entry(provider.to_string()).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    let prefs = entry.as_object_mut().expect("made an object above");
    for list in ["hiddenModels", "modelOrder"] {
        if !prefs.get(list).is_some_and(Value::is_array) {
            prefs.insert(list.into(), json!([]));
        }
    }
    prefs
}

/// Applies the model list operations of a settings patch onto the stored settings, as T3 does: favorites and hidden models change by entry, the
/// order is replaced for one provider, and `migrateModelPreferences` fills only what nothing has set.
fn apply_model_operations(stored: &mut Value, patch: &Map<String, Value>) -> Result<(), String> {
    let stored = stored.as_object_mut().ok_or("the stored settings are not an object")?;
    let migrate = patch.get("migrateModelPreferences").filter(|m| m.is_object());
    let migrated = |key: &str| migrate.and_then(|m| m.get(key));
    let mut favorites = stored.get("favorites").filter(|f| f.is_array()).or_else(|| migrated("favorites").filter(|f| f.is_array())).and_then(Value::as_array).cloned();
    if let Some(changes) = patch.get("setModelFavorites") {
        let list = favorites.get_or_insert_with(Vec::new);
        for change in list_of(changes, "setModelFavorites")? {
            let (provider, model) = (text(change, "provider")?, text(change, "model")?);
            let at = list.iter().position(|f| f["provider"] == provider && f["model"] == model);
            match (change["favorite"].as_bool().ok_or("favorite must be a boolean")?, at) {
                (true, None) => list.push(json!({"provider": provider, "model": model})),
                (false, Some(at)) => drop(list.remove(at)),
                _ => {}
            }
        }
    }
    if let Some(favorites) = favorites {
        stored.insert("favorites".into(), Value::Array(favorites));
    }
    let mut preferences = stored.get("providerModelPreferences").filter(|p| p.is_object()).or_else(|| migrated("providerModelPreferences").filter(|p| p.is_object())).and_then(Value::as_object).cloned();
    if let Some(changes) = patch.get("setModelsHidden") {
        let all = preferences.get_or_insert_with(Map::new);
        for change in list_of(changes, "setModelsHidden")? {
            let (provider, model) = (text(change, "provider")?, text(change, "model")?);
            let hide = change["hidden"].as_bool().ok_or("hidden must be a boolean")?;
            let hidden = provider_preferences(all, provider).get_mut("hiddenModels").and_then(Value::as_array_mut).expect("made a list above");
            hidden.retain(|m| m != model);
            if hide {
                hidden.push(json!(model));
            }
        }
    }
    if let Some(order) = patch.get("setProviderModelOrder") {
        let provider = text(order, "provider")?;
        let models = list_of(&order["modelOrder"], "modelOrder")?;
        if !models.iter().all(Value::is_string) {
            return Err("modelOrder must list model names".into());
        }
        provider_preferences(preferences.get_or_insert_with(Map::new), provider).insert("modelOrder".into(), Value::Array(models.clone()));
    }
    if let Some(preferences) = preferences {
        stored.insert("providerModelPreferences".into(), Value::Object(preferences));
    }
    Ok(())
}

/// `server.updateSettings`: the patch is merged into what is stored and the whole settings answer. A key that is no setting here is refused
/// instead of dropped.
pub struct UpdateSettings<'a>(pub &'a Value);

impl Message for UpdateSettings<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<UpdateSettings<'_>> for Core {
    fn handle(&mut self, UpdateSettings(payload): UpdateSettings<'_>) -> Result<Value, QueryFailure> {
        let patch = payload.get("patch").and_then(Value::as_object).ok_or_else(|| QueryFailure::Defect("Missing key\n  at [\"patch\"]".into()))?;
        if payload.get("providerInstanceMutation").is_some_and(|m| !m.is_null()) {
            return Err(settings_error("providerInstanceMutation", "create-provider-instance", "this server has the providers rca runs and no instances to add or remove"));
        }
        let known = wire::default_settings();
        if let Some(key) = patch.keys().find(|k| !known.contains_key(*k) && !EXTRA_SETTING_KEYS.contains(&k.as_str()) && !MODEL_OPERATIONS.contains(&k.as_str())) {
            return Err(settings_error(&format!("patch.{key}"), "normalize", &format!("{key} is not a setting this server stores")));
        }
        let _one_at_a_time = self.held().settings.lock().unwrap_or_else(|e| e.into_inner());
        let mut stored = self.stored_settings().map_err(|e| settings_error(SETTINGS_KEY, "read-file", &e.message()))?.unwrap_or_else(|| Value::Object(Map::new()));
        let settings: Map<String, Value> = patch.iter().filter(|(k, _)| !MODEL_OPERATIONS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        deep_merge(&mut stored, &Value::Object(settings));
        if let Some(replaced) = patch.get("providerModelPreferences").filter(|p| p.is_object()) {
            stored["providerModelPreferences"] = replaced.clone();
        }
        apply_model_operations(&mut stored, patch).map_err(|why| settings_error("patch", "normalize", &why))?;
        self.agent().run(&Op::StateSet { scope: SETTINGS_SCOPE.into(), key: SETTINGS_KEY.into(), value: stored.clone() }).map_err(|e| settings_error(SETTINGS_KEY, "write-file", &e.message()))?;
        self.log("settings.updated", &[("keys", patch.keys().cloned().collect::<Vec<_>>().join(","))]);
        Ok(Self::settings_with(Some(&stored)))
    }
}

impl Core {
    /// The settings the phone changed, as kept in device state: none when nothing was stored or the state cannot be read.
    fn stored_settings(&self) -> Result<Option<Value>, AgentError> {
        let read = self.agent().run(&Op::StateGet { scope: SETTINGS_SCOPE.into(), key: SETTINGS_KEY.into() })?;
        Ok(read.get("value").filter(|v| v.is_object()).cloned())
    }

    /// The settings as they are now: the defaults with what the phone changed over them.
    pub(crate) fn effective_settings(&self) -> Value {
        Self::settings_with(self.stored_settings().ok().flatten().as_ref())
    }

    /// `ServerSettings`: the defaults with what the phone changed over them.
    fn settings_with(stored: Option<&Value>) -> Value {
        let mut settings = Value::Object(wire::default_settings());
        if let Some(stored) = stored {
            deep_merge(&mut settings, stored);
        }
        settings
    }

    /// The settings `ServerConfig` shows: those stored when there are any.
    pub(crate) fn config_settings(&self) -> Option<Value> {
        let stored = self.stored_settings().ok().flatten()?;
        Some(Self::settings_with(Some(&stored)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_model_list_operations_when_applied_then_favorites_hidden_models_and_order_change_by_entry_and_a_migration_fills_only_what_is_unset() {
        // Given settings holding one favorite, and a patch that favorites one model and drops the first, hides one, and orders another provider
        let mut stored = json!({"favorites": [{"provider": "codex", "model": "a"}]});
        let patch = json!({
            "setModelFavorites": [{"provider": "codex", "model": "b", "favorite": true}, {"provider": "codex", "model": "a", "favorite": false}],
            "setModelsHidden": [{"provider": "codex", "model": "c", "hidden": true}, {"provider": "codex", "model": "c", "hidden": true}],
            "setProviderModelOrder": {"provider": "claudeAgent", "modelOrder": ["x", "y"]},
            "migrateModelPreferences": {"favorites": [{"provider": "codex", "model": "old"}]},
        });
        // When it is applied
        apply_model_operations(&mut stored, patch.as_object().unwrap()).unwrap();
        // Then favorites changed by entry, the model is hidden once, the order is set, and the migration did not overwrite the favorites
        assert_eq!(stored["favorites"], json!([{"provider": "codex", "model": "b"}]));
        assert_eq!(stored["providerModelPreferences"], json!({"codex": {"hiddenModels": ["c"], "modelOrder": []}, "claudeAgent": {"hiddenModels": [], "modelOrder": ["x", "y"]}}));
        // And a migration over unset settings is taken, while a malformed operation is refused
        let mut fresh = json!({});
        apply_model_operations(&mut fresh, json!({"migrateModelPreferences": {"favorites": [{"provider": "codex", "model": "old"}]}}).as_object().unwrap()).unwrap();
        assert_eq!(fresh["favorites"], json!([{"provider": "codex", "model": "old"}]));
        assert!(apply_model_operations(&mut json!({}), json!({"setModelsHidden": [{"provider": "codex"}]}).as_object().unwrap()).is_err());
    }

    #[test]
    fn given_a_patch_when_merged_then_objects_merge_by_key_and_any_other_value_is_replaced() {
        // Given settings with a nested object and a list, and a patch that changes one nested key, the list and a scalar
        let mut settings = json!({"a": {"b": 1, "c": 2}, "list": [1, 2], "flag": false});
        deep_merge(&mut settings, &json!({"a": {"c": 3}, "list": [9], "flag": true}));
        // Then the nested key beside the changed one stays, and the list and the scalar are the patch's
        assert_eq!(settings, json!({"a": {"b": 1, "c": 3}, "list": [9], "flag": true}));
    }
}
