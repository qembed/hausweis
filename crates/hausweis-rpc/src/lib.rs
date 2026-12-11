//! Compatibility façade for generated ConnectRPC contracts.
//!
//! Generated messages and service traits live together in hausweis-proto so
//! native services and Rust/WASM clients share identical Buffa message types.

pub use hausweis_proto::proto;
pub use hausweis_proto::proto::hausweis;
