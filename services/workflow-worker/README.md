# Workflow Worker

This is a separately deployable Rust Temporal Worker. It connects to the configured Temporal namespace and polls the `hausweis-platform-workflows` Task Queue.

The initial `PlatformProbeWorkflow` is an infrastructure smoke workflow only: it uses a durable Temporal timer and returns a deterministic result. It deliberately does not own business state or call domain databases. Product workflows are introduced with the relevant domain use case and Activities call the owning service's API/ports.

## Local run

The default configuration is loaded through the Temporal Rust SDK 1.4.0 environment configuration:

- `TEMPORAL_ADDRESS=127.0.0.1:7233`
- namespace: `default` unless overridden in the SDK client configuration
- task queue: `hausweis-platform-workflows`

Run after starting the Compose stack. The worker is already running in Compose; from the host, start a probe workflow:

```bash
TEMPORAL_ADDRESS=127.0.0.1:7233 cargo run -p hausweis-workflow-worker --bin start-probe -- local-smoke
```

Expected result: `workflow-worker-ready:local-smoke`. To run the worker outside Compose, set `TEMPORAL_ADDRESS=127.0.0.1:7233` and run `cargo run -p hausweis-workflow-worker`.

The Compose stack builds and runs this worker automatically.

## Rules

- Workflow code is deterministic: no direct I/O, system clock, random generation, Tokio timers or spawned tasks.
- Side effects belong in Activities.
- Activities must be idempotent and use explicit timeouts/retry policies.
- Workflow history contains orchestration state only; domain services own business state.
- Keep Workflow type names, Activity names and command ordering replay-compatible. Use SDK patching/versioning for incompatible changes.
- NATS remains the event transport. A single business process must not be orchestrated concurrently by both NATS choreography and Temporal.
