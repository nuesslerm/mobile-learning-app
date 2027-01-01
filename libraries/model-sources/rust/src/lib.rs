//! What the model table is looked up from. Each subscription says which models it offers, through its own command line and without
//! running a model; a public catalogue says what they can take in and what they cost. An answer is kept for a day.

mod application;
mod infrastructure;

pub use application::look_up::{look_up, LookedUp, Miss};
pub use application::ports::{Answer, Kept, Listing, Prices};
pub use infrastructure::command_lines::{CommandLines, Shell};
pub use infrastructure::kept_file::KeptFile;
pub use infrastructure::models_dev::ModelsDev;
