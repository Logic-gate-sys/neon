# Architecture overview

## System model

Neon is an intelligent harness operating across the user's computing environment. It coordinates specialized components; it is not one monolithic agent and it is not coupled to a particular operating system.

## Component architecture

The five components are the only top-level architectural boundaries. The
diagram shows the direction of work and the shared contract dependency; it
does not imply that the AI component can call the executor directly.

```mermaid
flowchart TB
    Person["User"]
    subgraph Neon["Neon — platform-independent core"]
        Surface["surface/\nLayer Dock · native overlays · interactive experiences"]
        Harness["harness/\nTask state · context · orchestration · approvals"]
        AI["ai/\nReasoning · planning · voice · grounding · learning"]
        Executor["executor/\nPerception · application interaction · verification"]
        Proto[("proto/\nVersioned shared contracts")]
    end
    Computer["Operating system and applications"]
    Model["Configured model provider"]

    Person <--> Surface
    Surface <-->|"mode, preview, approval, progress"| Harness
    Harness -->|"bounded planning context"| AI
    AI -->|"typed proposed plan"| Harness
    Harness -->|"observe, execute, verify"| Executor
    Executor -->|"observations and evidence"| Harness
    Executor <-->|"platform adapters"| Computer
    AI <-->|"provider interface"| Model

    Proto -. "contracts" .- Surface
    Proto -. "contracts" .- Harness
    Proto -. "contracts" .- AI
    Proto -. "contracts" .- Executor
```

## The five components

- **`harness/` — Central coordinator, context, state and orchestration.** Owns task lifecycle and coordinates the other components.
- **`executor/` — Computer perception, application interaction and verification.** Observes the computer environment, interacts with applications and verifies observable outcomes. Perception is part of the executor, not a separate architectural component.
- **`surface/` — Native overlay, Layer Dock and interactive visual experiences.** Presents contextual controls, plan previews, progress and generated interactive artifacts.
- **`ai/` — Intelligence, reasoning, voice, grounding, generation and learning.** Provides replaceable model-backed capabilities without owning task lifecycle or computer interaction. Internal capability contracts, model routing, provider adapters and runtime management remain model-agnostic.
- **`proto/` — Shared communication contracts.** Defines versioned contracts used by the components to communicate.

## Peer interaction modes

The Layer Dock exposes three equal interaction modes: **Voice**, **Interact**
and **Conversation**. They are modes over one active task and one shared live
context, not separate assistants or separate application shells.

- **Voice** uses local VAD, faster-whisper transcription and a local Kokoro or
  Piper synthesizer. Its utterance and the assistant response enter the same
  bounded context used by Interact and Conversation.
- **Interact** combines structured accessibility observations with local
  changed-region ONNX grounding for custom GPU canvases. The executor supplies
  frame references and dirty rectangles; the AI process does not capture
  windows or scan unchanged pixels.
- **Conversation** is grounded contextual dialogue attached to the active
  work. It can hand work to the other modes without becoming a chatbot-first
  interface.

The Python bridge keeps the existing planning request as its default operation
and dispatches bounded capability operations to the AI capability runtime.
The runtime owns a bounded in-memory live-context stream and adapters for
grounding, speech, declarative generation and skill learning. Optional model
libraries are loaded lazily; missing local dependencies produce explicit
capability errors and never trigger an implicit hosted fallback.

## Control loop

1. The executor perceives the relevant computer/application context.
2. The harness maintains task state and coordinates the work.
3. AI capabilities reason over structured context and produce a proposed plan.
4. The surface presents the plan and requests approval when required.
5. The executor performs bounded application actions while exposing progress.
6. The executor verifies results against expected outcomes.
7. The harness updates task state and coordinates recovery or user hand-back.

The harness enforces the approval boundary: execution cannot begin from the approval-waiting state without an approval response matching both the task ID and the exact plan revision. Rejection returns the task to the ready state; stale or cross-task approvals are rejected.

## Boundary constraints

- Keep the architecture to the five components above; do not promote internal capabilities such as perception into additional top-level components.
- Keep OS-specific APIs behind adapters inside the component that uses them.
- Do not require a bespoke integration for every application.
- Prefer accessibility and documented interfaces when available; use visual interaction as a general fallback.
- Treat model output and external application content as untrusted input.
- Make execution observable, interruptible and approval-aware.
- Keep conversation as one interaction mode among several, not the product's primary interface.
- Keep capabilities and model providers replaceable.

## Initial implementation strategy

Build one narrow vertical slice before expanding implementation details. The first slice should demonstrate context capture from an explicitly selected target, a visible plan preview, a bounded user-approved action and result verification. The first OS adapter is an implementation choice, not an architectural dependency of the core.

## AI capability boundaries

The AI package keeps its existing model catalogue, hardware detection,
downloader, model registry, routing, planner, local runtime and process metrics
as independent modules. The added capabilities are focused adapters:

- `grounding.py` accepts executor-provided frame references and changed
  rectangles and runs a local ONNX detector through DirectML. Its model output
  contract is normalized detections; it does not own capture or input.
- `voice.py` composes Silero VAD, faster-whisper STT, a local Kokoro/Piper TTS
  adapter and the shared context. Audio capture and playback remain surface or
  platform-adapter responsibilities.
- `generation.py` validates declarative surface specifications for tabs,
  plots, SVG, LaTeX, sliders and bidirectional variable anchors. It rejects
  native window-management fields and executable SVG content.
- `learning.py` ingests caller-supplied local documentation, records consented
  semantic demonstrations, and only marks a skill reusable after executor-
  supplied replay verification. "Not right" feedback clears its verified
  state pending correction.

The bridge operations are versioned by their operation names and bounded JSON
payloads. Large frame pixels are not serialized through JSON-lines; the host
resolves an opaque frame reference to the executor-owned changed-region frame.
Voice audio is passed as a bounded audio payload. The optional grounding and
speech extras are not required to import, test or run the existing planner.

## Model and resource independence

Neon defines capability contracts rather than embedding assumptions about a
specific model or provider. Reasoning, vision, speech recognition, speech
generation and embeddings are separate capabilities; each can be supplied by
different local or hosted implementations.

Model selection belongs inside `ai/`, while the harness consumes stable
capability results and remains responsible for task state, policy, approvals
and verification. The platform adapter reports hardware conditions; AI-side
routing applies the user's resource and execution-location policy before a
runtime is asked to load a model.

The ordinary-computer requirement is a first-class constraint: local inference
must be admitted against available memory and configured limits, account for
foreground pressure and battery policy, and release resources when capabilities
are idle. Hosted execution is never an implicit escape hatch. A user's explicit
local-model choice must fail visibly when it cannot run rather than silently
switching execution location.

The current implementation includes per-request hardware snapshots, local-first
routing, explicit hosted-mode opt-in, a verified local registry, a user-triggered
artifact downloader and a loopback llama.cpp reasoning adapter. Resource
admission still uses estimates and point-in-time snapshots; process-level
telemetry, adaptive GPU budgeting and ordinary-device benchmarks remain open.


### Planning model routing path

The first routed reasoning provider now connects model admission to the
existing planning interface. The hardware snapshot is requested for each
planning operation; the router chooses only among profiles with registered
providers. The selected provider remains behind the existing `ModelProvider`
contract, so the planner and Rust harness do not know which model or runtime
was selected.

```mermaid
sequenceDiagram
    participant H as Harness
    participant P as Planner
    participant R as RoutedModelProvider
    participant S as Hardware Snapshot
    participant M as ModelRouter
    participant A as Selected Provider

    H->>P: Plan task with bounded context
    P->>R: complete(system, prompt)
    R->>S: Read current resource snapshot
    S-->>R: RAM, CPU, GPU, battery, foreground pressure
    R->>M: Select reasoning profile under policy
    M-->>R: Eligible profile or rejection reasons
    alt Eligible profile exists
        R->>A: Complete structured planning request
        A-->>R: Model response
        R-->>P: Response text
    else No eligible profile
        R-->>P: Explicit provider error (no fallback)
    end
    P-->>H: Validated plan or failure
```


## Catalogue and installation trust boundary

The model catalogue is versioned data, not executable plugin code. The loader
validates source revisions, declared licenses, runtime requirements, capability
limits and artifact integrity metadata before a model can be considered for
installation. Catalogue entries must use immutable source commit identifiers;
floating branch names such as main are not acceptable for reproducible installs.

\`\`\`mermaid
flowchart LR
    Catalogue["Versioned catalogue\nmetadata only"] --> Validate["Schema and policy validation"]
    Validate --> User["User selects a model and confirms download"]
    User --> Download["Explicit user-triggered HTTPS download manager"]
    Download --> Verify["Verify size and SHA-256"]
    Verify --> Install["Atomic local registration"]
    Verify -->|Mismatch| Reject["Discard incomplete artifact"]
    Install --> Router["Hardware-aware model router"]
    Router --> Runtime["Capability-specific runtime adapter"]
\`\`\`

The first catalogue entry now pins a Qwen3 4B GGUF revision, Apache-2.0
license, artifact size and SHA-256. Its memory estimate and quality score remain
provisional until ordinary-device benchmarks are available. The user-facing
model catalogue command is read-only; downloading still requires an explicit
model-and-artifact request. Model weights are never downloaded or installed
automatically.


### Local model registry boundary

The local registry records verified files in a managed model directory. The
explicit downloader obtains only artifacts declared by the selected catalogue
revision, verifies exact size and SHA-256, and places verified bytes atomically.
Registration is accepted only when the file path remains inside the managed
directory. Re-verification detects files modified after registration.
Unregistration removes metadata only and never deletes model files.

\`\`\`mermaid
flowchart TD
    Selected["User-selected catalogue model"] --> UserDownload["Future explicit download manager"]
    UserDownload --> ManagedFile["Artifact stored in managed model directory"]
    ManagedFile --> Register["Registry verifies containment, size and SHA-256"]
    Register -->|Verified| Record["Atomic registry metadata update"]
    Register -->|Mismatch| Refuse["Reject registration"]
    Record --> VerifyLater["Re-verify before runtime load"]
    VerifyLater --> Runtime["Future runtime adapter"]
\`\`\`


The catalogue, local registry and router now have a clear admission boundary:
catalogue entries describe candidates; the local registry reports only exact,
integrity-verified installations; the router then evaluates resource and
execution policy. An uninstalled catalogue entry is never mistaken for a
runnable local model.

\`\`\`mermaid
flowchart LR
    Catalogue["Catalogue candidates"] --> Registry["Local installed registry"]
    Registry --> Integrity{"Revision and files verified?"}
    Integrity -->|No| Exclude["Exclude from local candidates"]
    Integrity -->|Yes| Capability["Capability filter"]
    Capability --> Router["Hardware and privacy policy router"]
    Router --> Runtime["Selected runtime adapter"]
\`\`\`


### Local reasoning runtime lifecycle

The first local runtime adapter is an optional backend for verified GGUF
reasoning models. It starts only an already-installed executable and model,
serves only on the loopback interface, and exposes the same OpenAI-compatible
provider boundary as hosted endpoints. The adapter does not choose a model;
the caller must first apply catalogue, registry and hardware-routing policy.

\`\`\`mermaid
sequenceDiagram
    participant H as Harness / AI caller
    participant R as Model Router
    participant I as Installed Registry
    participant L as llama.cpp Adapter
    participant P as Local llama-server

    H->>R: Select reasoning model under policy
    R-->>H: Eligible local profile
    H->>I: Resolve registered model artifacts
    I-->>H: Verified installed model
    H->>L: Start selected model
    L->>I: Re-check revision and artifact integrity
    I-->>L: Verified GGUF path
    L->>P: Launch server on 127.0.0.1
    P-->>L: Health endpoint ready
    L-->>H: Loopback OpenAI-compatible endpoint
    Note over L,P: After the configured idle timeout, the adapter terminates the local server.
    H->>L: Next task requests the model
    L->>P: Start a fresh local server on loopback
\`\`\`


## Persistent AI worker lifecycle

The Rust harness owns a persistent Python worker rather than spawning a new
Python process for each planning request. Requests and responses use bounded
newline-delimited JSON. The worker constructs the selected provider lazily,
keeps the local inference process warm across tasks, and releases it when Rust
closes the worker's stdin. The Windows bootstrap returns to the Layer Dock
after each workflow and reuses the same planning provider.

```mermaid
sequenceDiagram
    participant UI as Layer Dock
    participant H as Rust Harness
    participant W as Persistent Python Worker
    participant R as RoutedModelProvider
    participant L as Local Runtime

    UI->>H: Start task
    H->>W: JSON request line
    W->>R: Plan with current hardware snapshot
    R->>L: Reuse or load selected local model
    L-->>R: OpenAI-compatible local endpoint
    R-->>W: Structured model response
    W-->>H: JSON TaskPlan line
    H-->>UI: Preview, approval, execution and verification
    UI->>H: Start next task
    H->>W: Next JSON request line
    W->>R: Reuse routed provider and warm runtime
    R-->>W: Next plan
    W-->>H: Next JSON TaskPlan line
    Note over H,L: On application exit, Rust closes stdin and the worker stops the runtime.
```



### Native model-management integration boundary

The model catalogue CLI exposes a versioned JSON snapshot with curated model
metadata, artifact names and installation state. It deliberately omits artifact
download URLs from the UI response. The Rust harness validates the selected
model and artifact against a fresh catalogue snapshot before starting the
Python downloader as a separate child process.

```mermaid
sequenceDiagram
    participant U as User
    participant S as Native Surface
    participant H as Rust Harness
    participant C as Python Model CLI
    participant D as Download Manager
    participant R as Local Registry

    U->>S: Open model catalogue
    S->>H: Request catalogue snapshot
    H->>C: neon-models list --json
    C->>R: Read verified installation state
    R-->>C: Installed artifact records
    C-->>H: Versioned model metadata and status
    H-->>S: Validated catalogue snapshot
    U->>S: Select model and confirm artifact download
    S->>H: Request selected model/artifact
    H->>C: Validate against fresh catalogue snapshot
    H->>D: Start explicit download child process
    D->>D: HTTPS transfer, size and SHA-256 checks
    D->>R: Register verified artifact atomically
    R-->>S: Refreshable installation state
```

The JSON contract, Rust harness process adapter and first native Windows model
library screen are implemented. The user can inspect catalogue entries,
installation state and explicitly select the next missing artifact. The
harness revalidates that selection against a fresh catalogue snapshot before
launching the downloader. Transfer progress currently appears in the
application console; in-surface progress and cancellation controls remain
outstanding.


### Observing local inference resource use

The runtime exposes process-level measurements separately from catalogue
estimates. This distinction is important: catalogue values are admission hints;
live RSS, virtual/private memory and cumulative CPU time describe the running
inference process.

```mermaid
flowchart TD
    A[Harness requests runtime metrics] --> B{Local model loaded?}
    B -- No --> C[Return no active process measurement]
    B -- Yes --> D[Read inference child process]
    D --> E[Windows native process APIs]
    D --> F[Linux procfs]
    E --> G[Normalize memory and CPU time]
    F --> G
    G --> H[Return timestamped resource snapshot]
    H --> I[Future: sampled utilization and budget enforcement]
```

The current API reports resident memory, virtual/private memory and cumulative
CPU time. It does not yet calculate sampled CPU utilization or terminate a
process that exceeds a resource ceiling.


## Bounded Windows accessibility perception

Windows UI Automation is an opt-in extension of selected-window perception.
It starts from the HWND already associated with the user's selected target;
it never searches the desktop for additional application content. The UIA
client runs on a worker thread, traverses only the control view, and stops at
64 elements and four levels. The shared snapshot contains synthetic,
snapshot-scoped element IDs, parent relationships, control roles, enabled and
offscreen state, and a small allowlist of control labels. It never requests
ValuePattern text or document text. Password controls are marked and their
labels are omitted. Labels are capped at 120 characters and share the
perception text budget.

The bootstrap requires the user to set `NEON_ENABLE_ACCESSIBILITY=1` before
launching. It prints a notice when this mode is enabled. The default remains
metadata-only. Accessible names can still contain private information, so
the user should enable this only when they intend Neon to inspect the selected
window's control labels. The harness independently validates target ownership,
element IDs, parent references, depth, count, label lengths, and password
redaction before forwarding the snapshot to AI. Accessibility metadata is
context only; it grants no interaction permission.

```mermaid
flowchart TD
    User["User selects one window"] --> OptIn{"Accessibility opt-in enabled?"}
    OptIn -->|No| Metadata["Observe selected window metadata only"]
    OptIn -->|Yes| UIA["Windows UI Automation worker"]
    UIA --> Root["Resolve UIA root from selected HWND"]
    Root --> Walk["Control-view traversal"]
    Walk --> Bounds["64 controls · 4 levels · bounded labels"]
    Bounds --> Redact["Omit password labels and all field values"]
    Metadata --> Validate["Harness validates selected-target ownership"]
    Redact --> Validate
    Validate --> Context["Bounded snapshot passed to AI planner"]
    Context --> Review["Plan review remains a separate approval boundary"]
```

The current accessibility surface is observational only. Element IDs are not
yet executable targets; clicking, typing, scrolling, and file operations remain
unsupported until each receives a typed command, revalidation, approval, and
independent verification.

## Typed desktop action boundary

The executor accepts a deliberately small set of typed operations. A model
cannot submit arbitrary shell commands or raw input events. The harness checks
that every target ID belongs to the user's explicit selection, and every
state-changing operation is presented for approval before the Windows adapter
is called.

```mermaid
flowchart TD
    Goal["User goal + selected window"] --> Planner["AI proposes typed command"]
    Planner --> Validate["Harness validates command and selected target"]
    Validate --> Review["Surface presents exact operation for approval"]
    Review --> Decision{"Approved?"}
    Decision -->|No| Stop["No desktop action is executed"]
    Decision -->|Yes| Adapter["Windows interaction adapter"]
    Adapter --> Focus["focus_window: foreground selected window"]
    Adapter --> Minimize["minimize_window: minimize selected window"]
    Focus --> Verify["Read actual Windows window state"]
    Minimize --> Verify
    Verify --> Result["Mark step complete only with matching evidence"]
```

The current Windows action set is intentionally limited to focusing a
selected window and minimizing that same selected window. Focus also restores
a minimized window, providing a reversible path back. Minimization is verified
through the native minimized-state query; focus is verified against the actual
foreground window. The planner and harness share the same typed command
contract, and unsupported commands are rejected.
