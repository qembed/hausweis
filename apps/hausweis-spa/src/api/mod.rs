//! No network calls in test mode. This boundary will host generated Protobuf and
//! ConnectRPC bindings plus typed transport errors after contract stabilization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiMode {
    MockOnly,
}
pub const API_MODE: ApiMode = ApiMode::MockOnly;
