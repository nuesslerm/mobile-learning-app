use super::{client, media};
use mlua::{Error, Lua, LuaSerdeExt, Table, Value as LuaValue};
use serde_json::Value;
use std::path::Path;

fn err(e: String) -> Error {
    Error::runtime(e)
}

fn observe(
    lua: &Lua,
    table: &Table,
    id: &str,
    event: &str,
    ms: Option<u64>,
) -> mlua::Result<LuaValue> {
    let row = client::wait(id, event, ms.unwrap_or(10000)).map_err(err)?;
    let source = row["source"]
        .as_str()
        .ok_or_else(|| Error::runtime("missing fixture source"))?;
    let active: Table = table.get("_active")?;
    let queues: Table = table.get("_pending")?;
    if let Some(items) = queues.get::<Option<Table>>(source)? {
        for index in 1..=items.raw_len() {
            if items.raw_get::<String>(index)? == id {
                items.raw_remove(index)?;
                break;
            }
        }
    }
    if event == "consumed" && row["outcome"] != "cancelled" && row["outcome"] != "failed" {
        active.set(source, id)?;
    } else if active.get::<Option<String>>(source)?.as_deref() == Some(id) {
        active.set(source, LuaValue::Nil)?;
    }
    lua.to_value(&row)
}

pub fn install(lua: &Lua) -> mlua::Result<()> {
    let api = lua.create_table()?;
    api.set(
        "launch",
        lua.create_function(|_, (_, url): (Table, String)| client::launch_url(&url).map_err(err))?,
    )?;
    api.set(
        "wait_until_paired",
        lua.create_function(|_, (_, ms): (Table, Option<u64>)| {
            client::wait_paired(ms.unwrap_or(30000)).map_err(err)
        })?,
    )?;
    for kind in ["speech", "image", "video"] {
        api.set(
            kind,
            lua.create_function(
                move |_, (_, text, voice): (Table, String, Option<String>)| {
                    let res = media::generate(
                        &client::root().map_err(err)?,
                        kind,
                        &text,
                        &voice.unwrap_or_default(),
                    )
                    .map_err(err)?;
                    Ok(res["path"].as_str().unwrap_or_default().to_owned())
                },
            )?,
        )?;
    }
    for method in ["queue", "upload"] {
        api.set(
            method,
            lua.create_function(
                move |lua, (table, source, item): (Table, String, LuaValue)| {
                    let value: Value = lua.from_value(item)?;
                    let replace = method == "upload";
                    let inputs = if replace {
                        vec![value]
                    } else {
                        value
                            .as_array()
                            .ok_or_else(|| Error::runtime("queue needs a list of inputs"))?
                            .clone()
                    };
                    let result = client::upload(&source, &inputs, replace).map_err(err)?;
                    let ids: Vec<&str> = result["items"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|row| row["id"].as_str())
                        .collect();
                    let pending: Table = table.get("_pending")?;
                    let items = if replace {
                        lua.create_table()?
                    } else {
                        pending
                            .get::<Option<Table>>(source.as_str())?
                            .unwrap_or(lua.create_table()?)
                    };
                    for id in &ids {
                        items.push(*id)?;
                    }
                    pending.set(source, items)?;
                    if replace {
                        lua.to_value(&ids[0])
                    } else {
                        lua.to_value(&ids)
                    }
                },
            )?,
        )?;
    }
    api.set("_pending", lua.create_table()?)?;
    api.set("_active", lua.create_table()?)?;
    api.set(
        "wait",
        lua.create_function(
            |lua, (table, id, event, ms): (Table, String, String, Option<u64>)| {
                observe(lua, &table, &id, &event, ms)
            },
        )?,
    )?;
    for event in ["consumed", "finished"] {
        let wait_source = lua.create_function(
            move |lua, (table, source, ms): (Table, String, Option<u64>)| {
                let active: Table = table.get("_active")?;
                let queues: Table = table.get("_pending")?;
                let items: Option<Table> = queues.get(source.as_str())?;
                let current = if event == "finished" {
                    active.get::<Option<String>>(source.as_str())?
                } else {
                    None
                };
                let pending = items
                    .as_ref()
                    .map(|t| t.get::<Option<String>>(1))
                    .transpose()?
                    .flatten();
                let id = current.or(pending).ok_or_else(|| {
                    Error::runtime(format!(
                        "no {source} fixture queued by this script, use fixtures:wait with its id"
                    ))
                })?;
                observe(lua, &table, &id, event, ms)
            },
        )?;
        api.set(format!("wait_until_{event}"), wait_source)?;
    }
    api.set(
        "report",
        lua.create_function(|lua, _: Table| lua.to_value(&client::report().map_err(err)?))?,
    )?;
    api.set(
        "assert_queue_empty",
        lua.create_function(|_, (_, source): (Table, Option<String>)| {
            let report = client::report().map_err(err)?;
            if let Some(item) = report["pending"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| source.as_ref().is_none_or(|s| r["source"] == *s))
            {
                return Err(Error::runtime(format!(
                    "unused fixture {} for {}",
                    item["id"], item["source"]
                )));
            }
            Ok(())
        })?,
    )?;
    lua.globals().set("fixtures", api)
}

pub fn execute(path: &Path) -> Result<Value, String> {
    let lua = Lua::new();
    install(&lua).map_err(|e| e.to_string())?;
    lua.load(path).exec().map_err(|e| e.to_string())?;
    client::report()
}
