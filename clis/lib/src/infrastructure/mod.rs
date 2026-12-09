//! One adapter per technology behind the ports: git, cargo, and one publisher per registry kind.
pub mod cargo;
pub mod cargo_publish;
pub mod git;
pub mod git_sparse;
pub mod guard;
pub mod index_source;
pub mod help_table;
pub mod sparse_index;
pub mod usecases;
pub mod verbs;
pub mod wiring;
