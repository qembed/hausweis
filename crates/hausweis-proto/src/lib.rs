//! Generated Protobuf messages shared by native services and Rust/WASM clients.
pub use prost;

pub mod hausweis {
    pub mod access { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.access.v1.rs")); } }
    pub mod events { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.events.v1.rs")); } }
    pub mod identity { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.identity.v1.rs")); } }
    pub mod infrastructure { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.infrastructure.v1.rs")); } }
    pub mod organization { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.organization.v1.rs")); } }
    pub mod transport { pub mod v1 { include!(concat!(env!("OUT_DIR"), "/hausweis.transport.v1.rs")); } }
}
pub fn encode_message<M: prost::Message>(message: &M) -> Vec<u8> { message.encode_to_vec() }
pub fn decode_message<M>(bytes: &[u8]) -> Result<M, prost::DecodeError>
where M: prost::Message + Default { M::decode(bytes) }
