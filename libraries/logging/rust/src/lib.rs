//! The one logging stack of the Rust code: the backend services (through `service-kit`), `wf` and the desktop listener.
//! A caller states its service name once; everything else a record carries is inferred. The version comes from the calling
//! crate at compile time, the commit (`GIT_COMMIT`), host and OS at start, and the file and line from each call site.
//! Every sink is scrubbed (`redact`), and without an ingest (`Destination::from_env`) nothing leaves the process.

mod infrastructure;

#[cfg(feature = "testing")]
pub mod testing;

pub use infrastructure::destination::Destination;
pub use infrastructure::metrics::{MetricsSink, Reading};
#[cfg(feature = "metrics")]
pub use infrastructure::otlp_metrics::OtlpMetricsSink;
pub use infrastructure::spans;
#[cfg(feature = "oneshot")]
pub use infrastructure::sink::{self, chain, SpanSink};
pub use infrastructure::source::{function_of, Site, Source};
#[cfg(feature = "service")]
pub use infrastructure::subscriber::{build, build_with, current_traceparent, install, Telemetry};

/// This process's identity for `service`: the calling crate's version, and the commit and host it runs on.
#[macro_export]
macro_rules! source {
    ($service:expr) => {
        $crate::Source::new($service, env!("CARGO_PKG_VERSION"))
    };
}

/// The name of the function this is written in (the innermost named one: a closure or async block reports the function around
/// it), found at compile time; nothing is passed by hand.
#[macro_export]
macro_rules! function_name {
    () => {{
        fn __function_name_marker() {}
        $crate::function_of(::std::any::type_name_of_val(&__function_name_marker))
    }};
}

/// The call site of this line: file, line and function, all inferred.
#[macro_export]
macro_rules! site {
    () => {
        $crate::Site { file: file!(), line: line!(), function: ::std::option::Option::Some($crate::function_name!()) }
    };
}

/// A record made at this line, with its function: `record!("info", "started")`.
#[cfg(feature = "oneshot")]
#[macro_export]
macro_rules! record {
    ($level:expr, $message:expr) => {
        $crate::oneshot::Record::at($crate::site!(), $level, $message)
    };
}

/// Installs the service subscriber as the process default; keep the result alive until exit. `extra_secrets` are values the
/// environment does not name, scrubbed from every sink too.
#[cfg(feature = "service")]
#[macro_export]
macro_rules! init {
    ($service:expr) => {
        $crate::install($crate::source!($service), ::std::vec::Vec::new())
    };
    ($service:expr, $extra_secrets:expr) => {
        $crate::install($crate::source!($service), $extra_secrets)
    };
}

#[cfg(feature = "callsite")]
pub use infrastructure::{callsite};
#[cfg(feature = "cli")]
pub use infrastructure::{cli};
#[cfg(feature = "oneshot")]
pub use infrastructure::{oneshot};
pub use infrastructure::{redact};

pub use infrastructure::model;
