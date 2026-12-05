//! The leetcode-backend service: `infrastructure` implements the ports of `leetcode-backend-core`, `api` serves them over HTTP,
//! and `main.rs` wires the two. Its integration shards compile through the compiler cache kept on R2, B2 and Azure, in that read order.

pub mod api;
pub mod infrastructure;
