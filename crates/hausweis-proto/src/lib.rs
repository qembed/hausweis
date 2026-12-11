//! Generated Protobuf messages shared by native services and Rust/WASM clients.
//!
//! The source of truth is the repository-level `proto/` directory. Generated
//! files live in Cargo's build output and must never be edited manually.

pub use prost;

pub mod hausweis {
    pub mod access {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.access.v1.rs"));
        }
    }
    pub mod events {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.events.v1.rs"));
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
    pub mod transport {
        pub mod v1 {
            include!(concat!(env!("OUT_DIR"), "/hausweis.transport.v1.rs"));
        }
    }
}

/// Encode any generated Protobuf message for WebSocket or NATS binary transport.
pub fn encode_message<M: prost::Message>(message: &M) -> Vec<u8> {
    message.encode_to_vec()
}

/// Decode a Protobuf message from a WebSocket binary frame or NATS payload.
pub fn decode_message<M>(bytes: &[u8]) -> Result<M, prost::DecodeError>
where
    M: prost::Message + Default,
{
    M::decode(bytes)
}

#[cfg(test)]
mod tests {
    use super::{
        decode_message, encode_message,
        hausweis::{
            events::v1::EventEnvelope,
            transport::v1::{ClientFrame, ServerFrame},
        },
    };
    use prost_types::Timestamp;

    #[test]
    fn event_envelope_round_trips_for_nats_payloads() {
        let envelope = EventEnvelope {
            event_id: "8a34c3ce-1f54-4b6c-8a2f-4b79d2c68c51".into(),
            event_type: "organization.created".into(),
            event_version: 1,
            occurred_at: Some(Timestamp {
                seconds: 1_798_000_000,
                nanos: 0,
            }),
            producer: "organization-service".into(),
            tenant_id: "tenant-1".into(),
            subject_type: "organization".into(),
            subject_id: "org-1".into(),
            correlation_id: "corr-1".into(),
            causation_id: "cmd-1".into(),
            traceparent: "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01".into(),
            payload: vec![0x0a, 0x03, b'o', b'r', b'g'],
        };

        let decoded: EventEnvelope =
            decode_message(&encode_message(&envelope)).expect("valid event envelope");
        assert_eq!(decoded, envelope);
    }

    #[test]
    fn websocket_client_and_server_frames_round_trip() {
        let client = ClientFrame {
            message_id: "message-1".into(),
            request_id: "request-1".into(),
            correlation_id: "correlation-1".into(),
            message_type: "identity.login".into(),
            protocol_version: 1,
            payload: vec![1, 2, 3],
        };
        let server = ServerFrame {
            message_id: "message-2".into(),
            request_id: "request-1".into(),
            correlation_id: "correlation-1".into(),
            message_type: "identity.login.result".into(),
            protocol_version: 1,
            payload: vec![4, 5, 6],
        };

        let decoded_client: ClientFrame =
            decode_message(&encode_message(&client)).expect("valid client frame");
        let decoded_server: ServerFrame =
            decode_message(&encode_message(&server)).expect("valid server frame");

        assert_eq!(decoded_client, client);
        assert_eq!(decoded_server, server);
    }
}
