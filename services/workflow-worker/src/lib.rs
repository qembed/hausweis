use std::time::Duration;

use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{WorkflowContext, WorkflowContextView, WorkflowResult};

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
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<String> {
        let message = ctx.state(|state| state.message.clone());
        // Workflow timers are deterministic and persisted by Temporal.
        ctx.timer(Duration::from_secs(1)).await;
        Ok(format!("workflow-worker-ready:{message}"))
    }
}
