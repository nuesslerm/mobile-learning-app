//! Pure compute for the remote-chat-agent service: markdown to HTML, the Tamil marking picture and the text of
//! a Word file. No process, no network, no clock: a change to a route does not rebuild the rasteriser here.



mod domain;

pub use domain::{docx, js, md, tamil};
