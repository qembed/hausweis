use std::{error::Error, time::Duration};

use temporalio_client::{
    Client, ClientOptions, Connection,
    envconfig::LoadClientConfigProfileOptions,
};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    Runtime, Worker, WorkerOptions, WorkflowContext, WorkflowContextView, WorkflowResult,
};

/// Infrastructure smoke workflow. Product workflows are added with their owning
/// domain services; this type verifies the complete worker/server execution path.
#[workflow]
pub struct PlatformProbeWorkflow {
    message: String,
}

#[workflow_methods]
impl PlatformProbeWorkflow {
    #[init]
    fn new(_ctx: &WorkflowContextView, message: String) -> Self {
        Self { message }
    }

    #[run]
    async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<String> {
        let message = ctx.state(|state| state.message.clone());
        // Workflow timers are deterministic and persisted by Temporal.
        ctx.timer(Duration::from_secs(1)).await;
        Ok(format!("workflow-worker-ready:{message}"))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let runtime = Runtime::from_current_tokio(Default::default())?;
    let (connection_options, client_options) =
        ClientOptions::load_from_config(LoadClientConfigProfileOptions::default())?;
    let connection = Connection::connect(connection_options).await?;
    let client = Client::new(connection, client_options)?;

    let worker_options = WorkerOptions::new("hausweis-platform-workflows")
        .register_workflow::<PlatformProbeWorkflow>()?
        .build();

    tracing::info!(
        task_queue = "hausweis-platform-workflows",
        "Starting hAusWeis Temporal worker"
    );

    Worker::new(&runtime, client, worker_options)?.run().await?;
    Ok(())
}
