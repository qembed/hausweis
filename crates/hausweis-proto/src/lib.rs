//! Buffa-generated Protobuf messages and ConnectRPC service contracts.
//!
//! The repository-level proto/ directory is the source of truth. Messages,
//! zero-copy views and Connect service bindings are regenerated into OUT_DIR.

pub use buffa;

/// Generated Protobuf messages and ConnectRPC contracts shared by native
/// services and Rust/WASM clients.
pub mod proto {
    connectrpc::include_generated!();
}

#[cfg(test)]
mod tests {
    use buffa::Message;

    use super::proto::hausweis::{
        events::v1::EventEnvelope,
        transport::v1::{ClientFrame, ServerFrame},
    };

    #[test]
    fn event_envelope_round_trips_for_nats_payloads() {
        let envelope = EventEnvelope {
            event_id: "8a34c3ce-1f54-4b6c-8a2f-4b79d2c68c51".into(),
            event_type: "organization.created".into(),
            event_version: 1,
            producer: "organization-service".into(),
            tenant_id: "tenant-1".into(),
            subject_type: "organization".into(),
            subject_id: "org-1".into(),
            correlation_id: "corr-1".into(),
            causation_id: "cmd-1".into(),
            traceparent: "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01".into(),
            ..Default::default()
        };

        let decoded = EventEnvelope::decode_from_slice(&envelope.encode_to_vec())
            .expect("valid event envelope");
        assert_eq!(decoded, envelope);
    }

    #[test]
    fn websocket_frames_round_trip() {
        let client = ClientFrame {
            message_id: "message-1".into(),
            request_id: "request-1".into(),
            correlation_id: "correlation-1".into(),
            message_type: "identity.login".into(),
            protocol_version: 1,
            payload: vec![1, 2, 3],
            ..Default::default()
        };
        let server = ServerFrame {
            message_id: "message-2".into(),
            request_id: "request-1".into(),
            correlation_id: "correlation-1".into(),
            message_type: "identity.login.result".into(),
            protocol_version: 1,
            payload: vec![4, 5, 6],
            ..Default::default()
        };

        assert_eq!(
            ClientFrame::decode_from_slice(&client.encode_to_vec()).unwrap(),
            client
        );
        assert_eq!(
            ServerFrame::decode_from_slice(&server.encode_to_vec()).unwrap(),
            server
        );
    }
}
