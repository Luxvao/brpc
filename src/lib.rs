pub mod dispatcher;
pub mod error;
pub mod handler;
pub mod messages;
pub mod provider;

// Re-export brpc_proc_macro
pub use bincode;
pub use brpc_proc_macros::*;
