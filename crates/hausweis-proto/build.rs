use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let proto_root = "../../proto";
    let protos = [
        "../../proto/hausweis/events/v1/event_envelope.proto",
        "../../proto/hausweis/transport/v1/websocket.proto",
        "../../proto/hausweis/infrastructure/v1/runtime_service.proto",
        "../../proto/hausweis/identity/v1/identity_service.proto",
    ];

    for proto in protos {
        println!("cargo:rerun-if-changed={proto}");
    }

    let mut config = prost_build::Config::new();
    config.extern_path(".google.protobuf", "::prost_types");
    config.compile_protos(&protos, &[proto_root])?;

    Ok(())
}
