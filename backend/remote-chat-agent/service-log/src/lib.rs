//! Events for the service's own modules, written through `tracing` (the console line and the OTLP export are `service-kit`'s). The
//! event name is the message and the metadata rides in one `meta` object. Never pass a token, a cookie value or a credential.
//! A call site names typed fields, `log::info!("server.listening", port = port)`; the slice functions serve the sites whose fields are built at run time.

mod domain;
mod infrastructure;

pub use infrastructure::tail::{error, field, info, install_clock, tail, warn, Tail, TAIL_KEPT};

#[macro_export]
macro_rules! log_event {
    ($level:ident, $event:expr $(, $key:ident = $value:expr)* $(,)?) => {
        $crate::$level($event, &[$((stringify!($key), $crate::field(&$value))),*])
    };
}

#[macro_export]
macro_rules! log_info {
    ($($args:tt)*) => { $crate::log_event!(info, $($args)*) };
}
#[macro_export]
macro_rules! log_warn {
    ($($args:tt)*) => { $crate::log_event!(warn, $($args)*) };
}
#[macro_export]
macro_rules! log_error {
    ($($args:tt)*) => { $crate::log_event!(error, $($args)*) };
}
pub use crate::{log_error as error, log_info as info, log_warn as warn};
