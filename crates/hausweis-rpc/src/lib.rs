//! Generated Tonic clients and servers for backend-only gRPC transport.
//!
//! Protobuf message structs are re-exported from `hausweis-proto`; this crate
//! deliberately stays out of the Rust/WASM dependency graph.

pub use hausweis_proto as proto;

pub mod hausweis {
    pub mod identity {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.identity.v1.rs"));
        }
    }

    pub mod infrastructure {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.infrastructure.v1.rs"));
        }
    }
}
