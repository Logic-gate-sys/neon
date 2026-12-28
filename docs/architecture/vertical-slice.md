# First vertical slice

The first vertical slice connects the five component boundaries and proves the
request-to-verification control flow. It now includes a real Windows discovery
and focus adapter plus a process bridge from the Rust harness to the Python AI
planner. The surface now includes a bounded plan-review renderer, a native
Windows plan-review window with explicit Approve and Reject controls, and a
compact always-on-top Layer Dock entry selector, and a native task-result surface that separates action execution from independent verification. The persistent, contextual
Layer Dock and native desktop shell are still outstanding.

## Flow

1. The Windows executor discovers visible candidate windows without reading their contents.
2. The user selects one target and enters a natural-language task goal in the native Interact picker; the task request contains only that selection and goal.
3. `executor/` observes selected-window metadata through `PerceptionAdapter`; bounded Windows UI Automation structure is available only when the user explicitly enables accessibility observation.
4. The harness validates that observations contain only selected, non-duplicate targets and respect the requested content limits.
5. `PythonPlanningProvider` sends the task request and bounded observation to `python -m neon_ai.bridge`.
6. The Python AI package calls the configured OpenAI-compatible model endpoint and converts its response into the shared protocol-v1 `TaskPlan`.
7. The harness validates the plan, then `surface/` presents it through `ApprovalPresenter` and returns an explicit decision tied to the task ID and plan revision.
8. `harness/` validates that decision before calling the executor.
9. `executor/` performs the bounded typed action and independently verifies its outcome.
10. The harness marks the task complete only if verification covers every planned step exactly.
11. `ResultPresenter` displays the final status, per-step execution outcomes and verification evidence; rejected plans are explicitly shown as not executed.

## End-to-end control flow

```mermaid
flowchart TD
    Start(["Launch Neon"])
    Dock["Native Layer Dock\nVoice · Interact · Conversation"]
    Choice{"Selected entry mode?"}
    Cancel(["Close without selection"])
    Unsupported["Voice / Conversation\nnot connected in this bootstrap"]
    Discover["Discover visible windows\n(metadata only)"]
    Select["Native target picker\nSelect window + describe task goal"]
    Observe["Executor observes selected metadata"]
    Plan["AI planner proposes typed focus_window or minimize_window plan"]
    Review["Native plan review\nReject is focused by default"]
    Approved{"Explicitly approved?"}
    Reject(["Reject — no action"])
    Execute["Focus or minimize selected window"]
    Verify["Verify foreground-window state"]
    Complete(["Native task result\nstatus · actions · verification"])

    Start --> Dock --> Choice
    Choice -->|"Close"| Cancel
    Choice -->|"Voice or Conversation"| Unsupported
    Choice -->|"Interact"| Discover --> Select --> Observe --> Plan --> Review
    Review --> Approved
    Approved -->|"No / dismiss"| Reject
    Approved -->|"Yes"| Execute --> Verify --> Complete
```

## Current implementation

- Platform-neutral target discovery, perception, interaction and verification adapter traits.
- A Windows-native adapter that enumerates visible windows and observes metadata only for explicitly selected targets by default, with opt-in bounded UI Automation control-tree observation.
- Real Windows `focus_window` and `minimize_window` interactions with independent foreground/minimized-state verification.
- Explicit target-selection and bounded-perception contracts with JSON Schemas, including snapshot-scoped accessibility element IDs and parent relationships.
- Harness validation rejects observations of unselected/duplicate targets and over-limit content.
- A Python AI planner using a replaceable model-provider interface and an OpenAI-compatible endpoint adapter.
- A JSON process bridge and Rust `PythonPlanningProvider` that translate shared request/observation data into a protocol-v1 task plan.
- Typed command validation: the planner can propose only `focus_window` or `minimize_window`, and each command must reference a user-selected target.
- A bounded plan-review renderer that limits model-provided text before display.
- A bounded task-result renderer and native Windows result surface that distinguish executed actions from independently verified outcomes, and explicitly report rejected plans as not executed.
- A native Windows plan-review window that displays the bounded plan in a read-only scrollable view. Reject is focused by default; closing the window rejects the plan.
- A compact, always-on-top Windows Layer Dock entry selector with equal-sized Voice, Interact and Conversation choices. Interact enters the connected desktop workflow; Voice and Conversation are selectable but not yet wired to capabilities.
- A native Interact picker that displays discovered application names and titles, lets the user select one target, and captures a natural-language task goal capped at 512 characters by the shared protocol and harness.
- Explicit approval and task/plan-revision validation in the harness.
- Deterministic integration tests using in-memory adapters for approved and rejected workflows.

## Running the model bridge

Install the AI package in the Python environment available to the Neon process:

```bash
python -m pip install -e ai
```

Set `NEON_MODEL`, and optionally `NEON_BASE_URL`, `NEON_API_KEY`,
`NEON_MODEL_TIMEOUT`, and `NEON_PYTHON`. When running from a source checkout,
set `NEON_AI_PACKAGE_DIR` to the repository's `ai/` directory if the package
is not installed in that Python environment. The Rust harness constructs
`PythonPlanningProvider::from_env()` and supplies the task request and
perception snapshot; model credentials stay in the child process environment.

## Running the Windows bootstrap

On a Windows development machine, install the AI package into the Python
environment that Neon will launch:

```powershell
python -m pip install -e ai
$env:NEON_MODEL = "your-model-id"
# Set NEON_BASE_URL and NEON_API_KEY when your endpoint requires them.
cargo run -p neon-harness --features windows-desktop --bin neon
```

The bootstrap first opens the native Layer Dock. Select Interact to continue;
Voice and Conversation are visible peer entry modes but currently return an
explicit not-yet-connected notice. The Interact flow discovers visible windows and opens a native picker where the
user selects a target and describes the task goal. The selected target and goal (maximum 512 characters) are passed into the
planning context. The current planner accepts goals it can
map to the supported focus-window operation; unsupported goals are rejected
rather than converted into arbitrary commands. Neon then shows the native
plan-review window and verifies the foreground window after approval. Reject is focused by default; closing the review window rejects the
plan. This is a deliberately narrow end-to-end demonstration, not
the finished Neon interaction model.

## Deliberate limitations

The Windows adapter supports bounded accessibility observation only when
`NEON_ENABLE_ACCESSIBILITY=1` is set before launch. It traverses the selected
window's UI Automation control view, capped at 64 elements and four levels.
Only a small allowlist of control labels is retained; labels are capped at 120
characters and share the configured perception text budget. Password labels,
field values, and document text are not collected. The harness independently
validates target ownership, element identity, parent relationships, bounds and
password redaction. Accessible names can still contain private information,
so the default remains metadata-only.

The current Windows adapter supports two real interactions: focusing an
explicitly selected visible window and minimizing that selected window. Both
operations are typed, require plan approval, and are independently checked
against the resulting foreground/minimized window state. Minimizing is
reversible by focusing the same window again. It does not capture a screen, read document content or field values,
or perform general keyboard/mouse input. Accessibility element IDs are
observational only and cannot yet be clicked or used as action targets. Windows may deny foreground activation; in that case the action reports
failure rather than claiming success.

The Python planner is now wired to the Rust planning-provider boundary, but its
model call requires a configured compatible endpoint. The planner deliberately
emits only the currently supported `focus_window` and `minimize_window` commands; it rejects goals
that cannot be mapped to that operation and does not translate general goals
into arbitrary app operations. The Windows `ApprovalPresenter` now uses a dedicated native plan-review
window with a read-only scrollable plan and explicit Approve and Reject controls. The Layer Dock is currently a compact mode selector,
not a persistent system-wide overlay; it does not yet host contextual task
cards, live progress, direct manipulation, or the plan review itself. The CI suite validates compilation and deterministic
workflow behavior, not a live model call or interactive Windows session.

The next product step is turning the mode selector into the persistent Layer
Dock and moving contextual plan review, task progress and recovery controls
into that surface. Expand interaction only through typed, bounded
commands with independent verification. Keep platform-specific implementations
behind adapters within the existing five component boundaries.
