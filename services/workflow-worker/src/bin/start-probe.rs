use std::{error::Error, time::Duration};

use hausweis_workflow_worker::PlatformProbeWorkflow;
use temporalio_client::{
    Client, ClientOptions, Connection, WorkflowGetResultOptions, WorkflowStartOptions,
    envconfig::LoadClientConfigProfileOptions,
};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let message = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "local-compose".to_owned());

    let (connection_options, client_options) =
        ClientOptions::load_from_config(LoadClientConfigProfileOptions::default())?;
    let connection = Connection::connect(connection_options).await?;
    let client = Client::new(connection, client_options)?;

    let workflow_id = format!("platform-probe-{}", Uuid::new_v4());
    let handle = client
        .start_workflow(
            PlatformProbeWorkflow::run,
            message,
            WorkflowStartOptions::new("hausweis-platform-workflows", workflow_id).build(),
        )
        .await?;

    let result = tokio::time::timeout(
        Duration::from_secs(30),
        handle.get_result(WorkflowGetResultOptions::default()),
    )
    .await??;
    println!("{result}");
    Ok(())
}
