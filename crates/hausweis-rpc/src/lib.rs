//! Generated Tonic clients and servers for backend-only gRPC transport.
pub use hausweis_proto as proto;

pub mod hausweis {
    pub mod access {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.access.v1.rs"));
        }
    }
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
    pub mod organization {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.organization.v1.rs"));
        }
    }
}
