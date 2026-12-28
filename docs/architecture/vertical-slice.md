# First vertical slice

The first vertical slice connects the five component boundaries and proves the
request-to-verification control flow. It now includes a real Windows discovery
and focus adapter plus a process bridge from the Rust harness to the Python AI
planner. The surface now includes a bounded plan-review renderer and a bootstrap
Windows-native approval dialog. The full Layer Dock and native desktop shell
are still outstanding.

## Flow

1. The Windows executor discovers visible candidate windows without reading their contents.
2. The user explicitly selects one or more targets; the task request contains only those selections.
3. `executor/` observes selected targets through `PerceptionAdapter`, applying a bounded `PerceptionPolicy`.
4. The harness validates that observations contain only selected, non-duplicate targets and respect the requested content limits.
5. `PythonPlanningProvider` sends the task request and bounded observation to `python -m neon_ai.bridge`.
6. The Python AI package calls the configured OpenAI-compatible model endpoint and converts its response into the shared protocol-v1 `TaskPlan`.
7. The harness validates the plan, then `surface/` presents it through `ApprovalPresenter` and returns an explicit decision tied to the task ID and plan revision.
8. `harness/` validates that decision before calling the executor.
9. `executor/` performs the bounded typed action and independently verifies its outcome.
10. The harness marks the task complete only if verification covers every planned step exactly.

## Current implementation

- Platform-neutral target discovery, perception, interaction and verification adapter traits.
- A Windows-native adapter that enumerates visible windows and observes metadata only for explicitly selected targets.
- A real Windows `focus_window` interaction with independent foreground-window verification.
- Explicit target-selection and bounded-perception contracts with JSON Schemas.
- Harness validation rejects observations of unselected/duplicate targets and over-limit content.
- A Python AI planner using a replaceable model-provider interface and an OpenAI-compatible endpoint adapter.
- A JSON process bridge and Rust `PythonPlanningProvider` that translate shared request/observation data into a protocol-v1 task plan.
- Typed command validation: the planner can currently propose only `focus_window`, and that command must reference a user-selected target.
- A bounded plan-review renderer that limits model-provided text before display.
- A Windows-native approval dialog with the No button selected by default; closing it rejects the plan.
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

The bootstrap lists visible windows, asks the user to select one, requests a
plan for focusing that window, shows the native approval dialog, and verifies
the foreground window after approval. The dialog defaults to No; closing it
rejects the plan. This is a deliberately narrow end-to-end demonstration, not
the finished Neon interaction model.

## Deliberate limitations

The current Windows adapter supports one real interaction: focusing an
explicitly selected visible window. It does not capture a screen, inspect an
accessibility tree, read document content, or perform general keyboard/mouse
input. Windows may deny foreground activation; in that case the action reports
failure rather than claiming success.

The Python planner is now wired to the Rust planning-provider boundary, but its
model call requires a configured compatible endpoint. The planner deliberately
emits only the currently supported `focus_window` command; it does not yet
translate general goals into executable app operations. The Windows `ApprovalPresenter` currently uses a blocking native message box
as a bootstrap review surface. It is not the intended Layer Dock: there is no
system-wide overlay, three-mode dock, contextual panel, or running desktop shell yet. The CI suite validates compilation and deterministic
workflow behavior, not a live model call or interactive Windows session.

The next product step is replacing the bootstrap message box with the polished
Layer Dock and contextual plan-review experience that can host the connected
workflow. Expand interaction only through typed, bounded
commands with independent verification. Keep platform-specific implementations
behind adapters within the existing five component boundaries.
