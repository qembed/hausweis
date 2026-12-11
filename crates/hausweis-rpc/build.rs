use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let proto_root = "../../proto";
    let protos = [
        "../../proto/hausweis/infrastructure/v1/runtime_service.proto",
        "../../proto/hausweis/identity/v1/identity_service.proto",
        "../../proto/hausweis/organization/v1/organization_service.proto",
        "../../proto/hausweis/access/v1/access_control_service.proto",
    ];

    for proto in protos {
        println!("cargo:rerun-if-changed={proto}");
    }

    tonic_prost_build::configure()
        .build_client(true)
        .build_server(true)
        .extern_path(
            ".hausweis.infrastructure.v1",
            "::hausweis_proto::hausweis::infrastructure::v1",
        )
        .extern_path(
            ".hausweis.identity.v1",
            "::hausweis_proto::hausweis::identity::v1",
        )
        .extern_path(
            ".hausweis.organization.v1",
            "::hausweis_proto::hausweis::organization::v1",
        )
        .extern_path(
            ".hausweis.access.v1",
            "::hausweis_proto::hausweis::access::v1",
        )
        .compile_protos(&protos, &[proto_root])?;

    Ok(())
}
