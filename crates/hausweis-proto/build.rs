use std::{error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let proto_root = "../../proto";
    let protos = [
        "../../proto/hausweis/events/v1/event_envelope.proto",
        "../../proto/hausweis/transport/v1/websocket.proto",
        "../../proto/hausweis/infrastructure/v1/runtime_service.proto",
        "../../proto/hausweis/identity/v1/identity_service.proto",
        "../../proto/hausweis/organization/v1/organization_service.proto",
        "../../proto/hausweis/access/v1/access_control_service.proto",
        "../../proto/hausweis/passport/v1/passport_service.proto",
        "../../proto/hausweis/construction_project/v1/construction_project_service.proto",
        "../../proto/hausweis/project_documents/v1/project_documents_service.proto",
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

    // connectrpc-build 0.9.0 emits svc.register(ctx, request) for RPC
    // dispatch. That collides with its generated IdentityServiceExt::register
    // router helper when the proto RPC itself is named Register (upstream
    // issue connectrpc/connect-rust#309; the trait-qualified fix is tracked in
    // PR #324). Qualify the handler call without changing the Protobuf API.
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    for entry in fs::read_dir(&out_dir)? {
        let path = entry?.path();
        let is_identity_connect =
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.ends_with("hausweis.identity.v1.identity_service.__connect.rs")
                });
        if !is_identity_connect {
            continue;
        }

        let source = fs::read_to_string(&path)?;
        let fixed = source
            .replace(
                "svc.register(ctx, sreq)",
                "<_ as IdentityService>::register(&*svc, ctx, sreq)",
            )
            .replace(
                "svc.register(ctx, req)",
                "<_ as IdentityService>::register(&*svc, ctx, req)",
            );
        if fixed != source {
            fs::write(path, fixed)?;
        }
    }

    Ok(())
}
