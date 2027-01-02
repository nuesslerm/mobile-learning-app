use crate::domain::edit_row::COLUMNS;
use serde_json::{json, Map, Value};
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Writes one row of the edit-latency record: an `edit_stats.row` event whose fields are the row's columns, so it reaches the trace export and
/// the local store like any other event; a column the row does not know is left out.
pub struct RecordEdit {
    pub row: Map<String, Value>,
}

impl Message for RecordEdit {
    type Output = ();
    type Error = Infallible;
}

pub struct RecordEditHandler<'a> {
    /// The host a row that names none is written for.
    host: &'a str,
}

impl<'a> RecordEditHandler<'a> {
    pub fn new(host: &'a str) -> Self {
        Self { host }
    }
}

impl Handler<RecordEdit> for RecordEditHandler<'_> {
    fn handle(&mut self, RecordEdit { mut row }: RecordEdit) -> Result<(), Infallible> {
        if row.get("host").is_none_or(Value::is_null) {
            row.insert("host".into(), json!(self.host));
        }
        let fields: Vec<(&str, Value)> = COLUMNS.iter().filter_map(|c| row.remove(*c).filter(|v| !v.is_null()).map(|v| (*c, v))).collect();
        rca_service_log::info("edit_stats.row", &fields);
        Ok(())
    }
}
