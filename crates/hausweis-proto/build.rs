use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let proto_root = "../../proto";
    let protos = [
        "../../proto/hausweis/events/v1/event_envelope.proto",
        "../../proto/hausweis/transport/v1/websocket.proto",
        "../../proto/hausweis/infrastructure/v1/runtime_service.proto",
        "../../proto/hausweis/identity/v1/identity_service.proto",
        "../../proto/hausweis/organization/v1/organization_service.proto",
        "../../proto/hausweis/access/v1/access_control_service.proto",
    ];

    for proto in protos {
        println!("cargo:rerun-if-changed={proto}");
    }

    connectrpc_build::Config::new()
        .files(&protos)
        .includes(&[proto_root])
        .generate_json(false)
        .include_file("_connectrpc.rs")
        .compile()?;

    Ok(())
}
