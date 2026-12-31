mod cancel_clone;
mod follow_clones;
mod log;
mod show_clone;
mod start_clone;

use super::refusal::{refuse, Refused};
use agent_api_hosted::code as hosted_code;

pub use cancel_clone::{CancelClone, CancelCloneHandler};
pub use follow_clones::{FollowClones, FollowClonesHandler};
pub use show_clone::{ShowClone, ShowCloneHandler};
pub use start_clone::{StartClone, StartCloneHandler};
pub use log::Clones;

fn not_found(clone: &str) -> Refused {
    refuse(hosted_code::CLONE_NOT_FOUND, format!("no clone {clone}"))
}
