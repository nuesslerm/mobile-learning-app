use crate::domain::sample::Sample;
use crate::domain::ports::SampleStore;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

struct Inner {
    samples: Vec<Sample>,
    generation: u64,
    log: Option<File>,
}

/// Memory plus an append-only JSONL file, so a run survives the server and CI can read it afterwards.
pub struct LogStore {
    inner: Mutex<Inner>,
    arrived: Condvar,
}

impl LogStore {
    pub fn new(log: Option<&Path>) -> Result<Self, String> {
        let log = log.map(|p| OpenOptions::new().create(true).append(true).open(p).map_err(|e| e.to_string())).transpose()?;
        Ok(Self { inner: Mutex::new(Inner { samples: Vec::new(), generation: 0, log }), arrived: Condvar::new() })
    }
}

impl SampleStore for LogStore {
    fn append(&self, samples: Vec<Sample>) -> Result<(), String> {
        let mut inner = self.inner.lock().map_err(|e| e.to_string())?;
        for sample in samples {
            if let Some(log) = inner.log.as_mut() {
                writeln!(log, "{}", serde_json::to_string(&sample).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
            inner.samples.push(sample);
        }
        self.arrived.notify_all();
        Ok(())
    }

    fn all(&self) -> Vec<Sample> {
        self.inner.lock().map(|i| i.samples.clone()).unwrap_or_default()
    }

    fn wait_from(&self, index: usize, timeout: Duration) -> Vec<Sample> {
        let Ok(inner) = self.inner.lock() else { return Vec::new() };
        let Ok((inner, _)) = self.arrived.wait_timeout_while(inner, timeout, |i| i.samples.len() <= index && i.generation == 0) else { return Vec::new() };
        inner.samples.get(index..).map(<[Sample]>::to_vec).unwrap_or_default()
    }

    fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.samples.clear();
            inner.generation += 1;
            self.arrived.notify_all();
            inner.generation = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: u64) -> Sample {
        Sample { t, ..Sample::default() }
    }

    #[test]
    fn given_a_waiting_reader_when_a_sample_is_appended_then_it_wakes_with_it_and_the_log_file_has_the_line() {
        let log = std::env::temp_dir().join(format!("perf-stream-log-{}.jsonl", std::process::id()));
        let store = std::sync::Arc::new(LogStore::new(Some(&log)).unwrap());
        let reader = { let store = store.clone(); std::thread::spawn(move || store.wait_from(0, Duration::from_secs(5))) };
        std::thread::sleep(Duration::from_millis(100));
        store.append(vec![at(7)]).unwrap();
        assert_eq!(reader.join().unwrap(), vec![at(7)]);
        assert!(std::fs::read_to_string(&log).unwrap().contains("\"t\":7"));
    }

    #[test]
    fn given_samples_when_read_from_an_index_then_only_the_later_ones_return_and_a_timeout_returns_none() {
        let store = LogStore::new(None).unwrap();
        store.append(vec![at(1), at(2)]).unwrap();
        assert_eq!(store.wait_from(1, Duration::from_millis(10)), vec![at(2)]);
        assert!(store.wait_from(2, Duration::from_millis(10)).is_empty());
    }
}
