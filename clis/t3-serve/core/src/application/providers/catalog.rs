//! The provider accounts a client chooses from, with their models, and the server's config that names them.
use crate::application::core::Core;
use crate::application::failure::{QueryFailure, field};
use crate::application::held::Held;
use crate::application::ports::Op;
use crate::application::providers::sign_in::refusal;
use serde_json::{Value, json};
use std::convert::Infallible;
use t3_contracts::wire;
use t3_contracts::time::iso;
use t3_contracts::wire::{ConfigInput, Model};
use use_case::blocking::{Handler, Message};

pub struct ReadServerConfig;

impl Message for ReadServerConfig {
    type Output = Value;
    type Error = Infallible;
}

impl Handler<ReadServerConfig> for Core {
    fn handle(&mut self, ReadServerConfig: ReadServerConfig) -> Result<Value, Infallible> {
        let models = self.0.catalog.models();
        let models = models.iter().map(|m| Model { slug: &m.slug, name: &m.name }).collect();
        let mut config = wire::server_config(&ConfigInput { environment: self.descriptor(), cwd: &self.0.env.cwd, models, now: &iso(self.0.clock.now_ms()) });
        if let (Some(settings), Some(map)) = (self.config_settings(), config.as_object_mut()) {
            map.insert("settings".into(), settings);
        }
        let providers = config["providers"].as_array_mut().expect("server_config builds providers");
        for driver in self.apply_provider_catalog(providers) {
            let settings = &mut config["settings"]["providerInstances"];
            if !settings.is_object() {
                *settings = json!({});
            }
            settings.as_object_mut().unwrap().entry(&driver)
                .or_insert_with(|| json!({"driver": driver, "enabled": true}));
        }
        Ok(config)
    }
}

/// `server.refreshProviders`: the accounts group looks again at the providers (one, or all), and the answer is the providers as signed in or
/// out.
pub struct RefreshProviders<'a>(pub &'a Value);

impl Message for RefreshProviders<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<RefreshProviders<'_>> for Core {
    fn handle(&mut self, RefreshProviders(payload): RefreshProviders<'_>) -> Result<Value, QueryFailure> {
        let instance = payload.get("instanceId").and_then(Value::as_str).filter(|i| !i.is_empty());
        if instance.is_some_and(|i| self.configured_instance(i, "refresh").is_err()) {
            return Ok(json!({"providers": []}));
        }
        let models = self.0.catalog.models();
        let models: Vec<_> = models.iter().map(|m| Model { slug: &m.slug, name: &m.name }).collect();
        let checked_at = iso(self.now_ms());
        let mut providers = wire::providers(&models, &checked_at);
        self.apply_provider_catalog(&mut providers);
        if let Some((instance, cwd)) = t3_contracts::payload::workspace_provider_refresh(payload) {
            if let Some(provider) = providers.iter_mut().find(|row| row["instanceId"] == instance) {
                self.set_workspace_catalog(provider, cwd, &checked_at);
            }
        } else {
            self.account(instance.unwrap_or_default(), "refresh", &Op::AccountsRefresh { provider: instance.map(str::to_string) })?;
            let listed = self.account(instance.unwrap_or_default(), "refresh", &Op::AccountsList)?;
            let logins: Vec<(String, String)> = listed["providers"].as_array().into_iter().flatten().filter_map(|p| Some((p["provider"].as_str()?.to_string(), p["status"].as_str()?.to_string()))).collect();
            wire::apply_provider_logins(&mut providers, &logins);
        }
        Ok(json!({"providers": providers}))
    }
}

/// `server.updateProvider`: a provider's CLI is part of the service's image, so a version is updated by shipping the image.
pub struct UpdateProvider<'a>(pub &'a Value);

impl Message for UpdateProvider<'_> {
    type Output = Value;
    type Error = QueryFailure;
}

impl Handler<UpdateProvider<'_>> for Core {
    fn handle(&mut self, UpdateProvider(payload): UpdateProvider<'_>) -> Result<Value, QueryFailure> {
        let provider = field(payload, "provider")?;
        let reason = if self.configured_instance(provider, "update").is_ok() { "The provider CLIs are part of the service's image; ship a new image to update one" } else { "This provider does not support one-click updates." };
        Err(QueryFailure::Error(json!({"_tag": "ServerProviderUpdateError", "provider": provider, "reason": reason})))
    }
}

impl Core {
    pub(crate) fn apply_provider_catalog(&self, rows: &mut [Value]) -> Vec<String> {
        let providers = match self.0.agent.catalog_providers() {
            Ok(providers) => providers,
            Err(error) => {
                self.log("catalog.providers.failed", &[("error", error.message())]);
                return Vec::new();
            }
        };
        let mut installed = Vec::new();
        for provider in providers {
            let Some(row) = rows.iter_mut().find(|row| row["instanceId"] == provider.driver.as_str()) else { continue };
            row["enabled"] = json!(true);
            row["installed"] = json!(true);
            row["status"] = json!("ready");
            // The executor's credential-file probe cannot rule out Keychain or environment login.
            row["auth"]["status"] = json!(if provider.signed_in == Some(true) { "authenticated" } else { "unknown" });
            row.as_object_mut().unwrap().remove("message");
            if provider.driver != "opencode" || provider.models.len() > 1 || row["models"].as_array().is_none_or(Vec::is_empty) {
                row["models"] = json!(provider.models.iter().map(|model| {
                    json!({"slug": model.slug, "name": model.name, "isCustom": false, "capabilities": null})
                }).collect::<Vec<_>>());
            }
            installed.push(provider.driver);
        }
        installed
    }

    pub(crate) fn held(&self) -> &Held {
        &self.2
    }

    fn set_workspace_catalog(&self, provider: &mut Value, cwd: &str, checked_at: &str) {
        let Some(driver) = provider["driver"].as_str() else { return };
        let catalog = match self.0.agent.run(&Op::ProviderCommands { root: cwd.into(), driver: driver.into() }) {
            Ok(catalog) => catalog,
            Err(error) => {
                self.log("catalog.workspace.failed", &[("error", error.message())]);
                return;
            }
        };
        let mut skills = Vec::new();
        let mut slash_commands = Vec::new();
        for command in catalog["commands"].as_array().into_iter().flatten() {
            let Some(name) = command["name"].as_str().filter(|name| !name.trim().is_empty()) else { continue };
            let mut item = json!({"name": name});
            if let Some(description) = command["description"].as_str().filter(|description| !description.trim().is_empty()) {
                item["description"] = description.into();
            }
            match command["kind"].as_str() {
                Some("skill") => {
                    let Some(path) = command["path"].as_str().filter(|path| !path.trim().is_empty()) else { continue };
                    item["path"] = path.into();
                    item["enabled"] = true.into();
                    skills.push(item);
                }
                Some("command") => {
                    if let Some(hint) = command["argument_hint"].as_str().filter(|hint| !hint.trim().is_empty()) {
                        item["input"] = json!({"hint": hint});
                    }
                    slash_commands.push(item);
                }
                _ => {}
            }
        }
        provider["workspaceSnapshots"] = json!([{"cwd": cwd, "checkedAt": checked_at, "slashCommands": slash_commands, "skills": skills}]);
    }

    /// The provider instance's refusal when it is not one of the configured instances (the pin: it was removed since the phone listed it).
    pub(crate) fn configured_instance(&self, instance: &str, operation: &str) -> Result<(), QueryFailure> {
        match wire::providers(&[], "").iter().any(|p| p["instanceId"] == instance) {
            true => Ok(()),
            false => Err(refusal(instance, operation, "This provider instance is no longer available.")),
        }
    }
}
