# Neon AI

The `ai/` component provides replaceable intelligence capabilities used by the
harness: reasoning, planning, voice, grounding, generation and learning.

## Model-backed task planning

The first concrete capability turns a task goal and explicitly observed desktop
context into a structured, ordered plan. It uses a replaceable
`ModelProvider` boundary and currently includes an OpenAI-compatible
chat-completions adapter. That adapter can target hosted APIs or local inference
servers that implement the same wire format.

## Explicit local-first provider configuration

The live bridge uses `RoutedModelProvider`. Local inference is the default;
Neon never silently sends a task to a hosted endpoint when a local model is
missing, too large, or unavailable.

| Variable | Purpose |
| --- | --- |
| `NEON_MODEL_MODE` | `local` (default) or explicitly `hosted` |
| `NEON_MODEL` | Optional preferred local model ID; required in hosted mode |
| `NEON_MODEL_CATALOGUE` | Catalogue JSON path; defaults to the bundled catalogue |
| `NEON_MODEL_DIR` | Managed model directory; defaults to `~/.neon/models` |
| `NEON_LLAMA_SERVER` | Path/name of an already-installed `llama-server` executable |
| `NEON_MAX_MODEL_MEMORY_MB` | Maximum local model RAM budget; defaults to 4096 MiB |
| `NEON_RESERVE_MEMORY_MB` | RAM reserve for the OS and other apps; defaults to 1536 MiB |
| `NEON_MODEL_THREADS` | CPU threads for local inference; defaults to at most four |
| `NEON_MODEL_CONTEXT_SIZE` | Local context size; defaults to 4096 tokens |
| `NEON_MODEL_GPU_LAYERS` | Explicit llama.cpp GPU layer override; defaults to zero |
| `NEON_MODEL_STARTUP_TIMEOUT` | Local server startup timeout; defaults to 120 seconds |
| `NEON_MODEL_IDLE_TIMEOUT_SECONDS` | Unload an idle local model after this many seconds; defaults to 300; zero disables idle unloading |
| `NEON_MODEL_TIMEOUT` | Completion request timeout; defaults to 90 seconds locally |
| `NEON_BASE_URL` | Required endpoint when hosted mode is explicitly selected |
| `NEON_API_KEY` | Optional bearer token for an explicitly configured endpoint |

To use hosted inference, set `NEON_MODEL_MODE=hosted`, `NEON_MODEL` and
`NEON_BASE_URL`. Remote endpoints must use HTTPS. HTTP is accepted only for
loopback addresses. There is no default OpenAI endpoint and no automatic
hosted fallback.

Local mode currently supports verified, installed reasoning models using the
llama.cpp adapter. The first catalogue entry is Qwen3 4B Q4_K_M, with a pinned
revision, Apache-2.0 license, declared artifact size and verified SHA-256. Its
resource estimate and quality-ranking score are provisional; Neon has not yet
benchmarked latency or peak memory across supported hardware. Neon does not
download or install models automatically.


## Rust harness integration

The Rust harness invokes the process bridge with:

```bash
python -m neon_ai.bridge
```

The bridge reads newline-delimited JSON objects from stdin, each containing
`request` and `observed_context`, and writes one JSON response per line.
Diagnostics go to stderr. Each request and response is capped at 1 MiB. The
Rust `PythonPlanningProvider` keeps this worker alive across tasks; closing
its stdin causes the worker to release its runtime and exit.

Install the package in the Python environment used by the Neon process:

```bash
python -m pip install -e ai
```

Set the local or hosted provider variables in the environment inherited by
Neon. Use `NEON_PYTHON` to select the Python executable. When running directly
from a source checkout without installing the package, set
`NEON_AI_PACKAGE_DIR` to the repository's `ai/` directory.

## Command boundary

The planner currently understands one executable desktop command:
`focus_window`. It may emit that command only for a target present in the
explicitly selected observation. Plans without a supported executable command
are rejected before they reach the approval surface; Neon does not ask users to
approve actions it cannot perform. The model
cannot supply arbitrary shell commands, scripts, keyboard sequences or
untyped operations. Every generated action is marked as requiring approval;
the Rust harness remains responsible for lifecycle, approval, execution and
verification.

Keep provider-specific code behind `ModelProvider`. The capability layer must
not own desktop access or task lifecycle. Future capabilities (voice, visual
grounding, document understanding, learning) should remain independently
installable modules rather than becoming mandatory dependencies of the core.

## Hardware-aware model routing

`model_routing.py` defines provider-neutral capability and resource contracts:
`Capability`, `ExecutionLocation`, `HardwareSnapshot`, `ModelProfile`,
`ResourcePolicy`, and `ModelRouter`. It does not import an inference SDK,
inspect the operating system, or call a model endpoint. Platform adapters
supply a point-in-time hardware snapshot; the catalogue supplies measured or
conservatively estimated model requirements.

The `capabilities.py` module also defines model-neutral typed contracts for
reasoning, vision, speech recognition, speech generation and embeddings. These
interfaces describe the work Neon needs done; provider adapters translate them
to model-specific APIs. The existing text-completion adapter remains an
implementation detail for the current planning slice, not the universal AI API.

`RoutedModelProvider` connects the routing policy to the existing planning
provider contract. It receives explicit model profiles, a registry of configured
providers and a hardware-snapshot callback. It rechecks hardware for every
planning request, selects an eligible reasoning model, and delegates the
completion. Local execution is the default; hosted locations require explicit
opt-in. An explicitly preferred model that is not eligible fails with a useful
error instead of falling back to another model. Profiles without a registered
provider are not considered. The live Python bridge constructs this routed
provider from explicit configuration. Local mode uses the catalogue, verified
registry and llama.cpp adapter; hosted mode requires explicit mode and endpoint
configuration.

The router filters candidates by capability, explicitly permitted execution
locations, memory budget, CPU/GPU requirements, battery policy and foreground
resource pressure. It then selects the highest curated-score eligible candidate.
An explicitly preferred model that is unavailable or ineligible produces no
selection; the router does not silently substitute a different model or move
work to a hosted provider.

The memory budget is bounded by both the configured Neon limit and currently
available memory after a reserve for the operating system and other apps.
These estimates are admission-control inputs, not guarantees of runtime memory
use. A real runtime manager must additionally observe actual process memory,
load failures, latency and device conditions.

```mermaid
flowchart TD
    Request["Capability request"]
    Catalogue["Curated model profiles"]
    Snapshot["Platform hardware snapshot"]
    Policy["User resource and privacy policy"]
    Filter["Eligibility checks\ncapability · location · memory · compute"]
    Rank["Rank eligible models by measured quality"]
    Decision{"Eligible model?"}
    Selected["Selected model profile\npassed to runtime adapter"]
    Explain["Explain unavailable capability\nno silent fallback"]

    Request --> Filter
    Catalogue --> Filter
    Snapshot --> Filter
    Policy --> Filter
    Filter --> Decision
    Decision -->|"Yes"| Rank --> Selected
    Decision -->|"No"| Explain
```

This is not yet a complete model manager. The catalogue currently contains one
verified local reasoning candidate. Its artifact metadata is pinned, but its
resource estimate and ranking score remain provisional until Neon benchmarks
latency and peak memory on ordinary hardware. The current runtime supports
only one local reasoning model at a time. Hardware snapshots currently cover system RAM, CPU
cores, CPU load pressure, battery state on Windows/Linux and low available
memory. Larger local models are deferred under resource pressure or on battery
unless the user explicitly opts in. The runtime leaves at least one CPU core
available by default. GPU memory telemetry
and dynamic process-level resource monitoring remain outstanding.


## Versioned model catalogue

The catalogue is a separate, versioned metadata document packaged at
`neon_ai/data/models.json`, validated against
`neon_ai/data/model-catalogue-v1.schema.json`. Load it with
`neon_ai.catalogue.load_catalogue(path)`. The loader exposes model metadata
and indexes entries by capability; it does not download weights or initialize
a runtime.

Each entry must identify its source repository and immutable revision, license,
runtime, capability set, resource estimates, and one or more downloadable
artifacts. Every artifact requires an HTTPS URL, plain filename, declared size
and SHA-256 digest. The loader rejects non-HTTPS sources, path-like filenames,
invalid digests, duplicate IDs, unsupported capability names and catalogues
with more than three entries for any one capability.

The checked-in catalogue is intentionally empty for now. We should not ship
models based on a model name and approximate parameter count alone: before
adding an entry, verify the exact artifact revision, quantization, license,
file size, checksum, runtime compatibility and performance on ordinary
hardware. This avoids presenting unverified or un-installable model choices as
supported downloads. The catalogue schema and loader are ready for those
curated entries.

A catalogue entry is descriptive metadata, not permission to download or run
anything. `ModelDownloadManager` provides an explicit download operation for
one artifact declared by a selected catalogue model. It streams over HTTPS,
rejects HTTPS-to-HTTP redirects, supports HTTP range resumption, checks free
disk space, enforces the declared byte size and SHA-256, and atomically moves a
verified artifact into the managed model directory. Cancellation retains the
partial file so a later explicit call can resume it.

Downloading does not register or execute the model. The caller must separately
call `InstalledModelRegistry.register_verified_artifact` after the download
succeeds. Neon never downloads or installs models automatically.


## Installed model registry

The persisted registry format is documented in
`neon_ai/data/installed-model-registry-v1.schema.json`. It is versioned
separately from the distributable catalogue because installed state is local
to each user's machine.

`InstalledModelRegistry` stores metadata for artifacts
that the user has already downloaded into Neon's managed model directory.
`register_verified_artifact(model, artifact, path)` accepts
only an artifact declared by that catalogue model, checks that the file is
inside the managed directory, and verifies its exact byte size and SHA-256
before persisting its registration. Registration does not download, execute,
or delete model files.

The registry supports listing and lookup, re-verification of registered files,
and metadata-only unregistration. If a file is changed after registration,
`verify(model_id)` returns false. Unregistration deliberately
leaves files untouched so that deleting metadata cannot unexpectedly destroy
user data. The registry refuses to replace a registered model with a different
revision without an explicit removal first.

The verified download manager and local registry foundations are implemented.
The remaining installation work is a user-facing catalogue/download surface,
clear progress and cancellation controls, and connecting successful
registration to model selection in the Layer Dock.


The registry's `available_models(catalogue, capability)` method is the
selection boundary between catalogue metadata and the router: it returns only
models whose exact catalogue revision and declared runtime/license/capabilities
match the installed record and whose registered files still pass integrity
verification. Uninstalled, stale or modified models are not offered as local
runtime candidates.


## Optional local llama.cpp runtime

`LlamaCppRuntime` is the first concrete runtime adapter. It is deliberately
separate from the model catalogue and the router. It does not install llama.cpp
or download weights: the user must install the runtime separately, and the
model must already be registered and pass integrity verification.

The initial adapter supports local reasoning models with one registered GGUF
file. It starts the configured `llama-server` executable without a shell,
binds only to `127.0.0.1`, waits for its health endpoint, and returns an
OpenAI-compatible base URL that can be passed to
`OpenAICompatibleProvider`. Only one local server is active per adapter instance; selecting a different
eligible local model unloads the previous model before loading the next. GPU
offload, context size and CPU thread count are explicit runtime settings rather
than automatic assumptions. The server is loopback-only and its built-in web UI
is disabled.

The runtime protects in-flight requests from idle unloading and unloads the
model after the configurable idle timeout (five minutes by default). A later
task reloads it on demand. This avoids keeping several gigabytes resident
indefinitely while still reusing warm weights during active work.

This is not yet a complete local inference manager. Process-level memory/CPU
telemetry, adaptive thread/GPU budgeting, vision projector support, speech
runtimes, and runtime installation remain outstanding.


## Persistent worker and model lifetime

The Rust harness keeps one Python bridge process alive for the lifetime of its
planning provider. The bridge lazily constructs the configured route on its
first request and retains the selected runtime between later requests. The
Windows bootstrap returns to the Layer Dock after each task and reuses the same
planner. When the application exits, Rust closes the worker's stdin; the Python
worker then shuts down its local runtime. This avoids reloading model weights
for every task while still releasing the model when Neon closes.


## Explicit model artifact downloads

`ModelDownloadManager.download_artifact(model, artifact, ...)` is an explicit
operation; constructing the manager or loading the catalogue performs no
network requests. It accepts only artifacts declared by the selected model,
uses HTTPS-only redirects, supports resumable partial downloads, checks the
available disk reserve, and verifies both the exact size and SHA-256 before
atomically placing the completed file. A cancelled download retains its
partial data for a later resume.

After a successful download, the caller separately registers the file with
`InstalledModelRegistry.register_verified_artifact`. This separation prevents
a downloaded file from being treated as an installed or runnable model before
the registry verifies it.


## UI-facing model manager API

`ModelManager` combines the packaged catalogue, local registry and explicit
download manager for a future native model-management surface. Its
`list_models(capability)` method is read-only: it reports model metadata,
registered artifacts, missing artifacts and verification state without
starting downloads. `download_and_register(model_id, artifact_filename)`
performs one explicitly requested artifact download and registers it only
after both the downloader and registry verify the bytes. Multi-artifact models
remain unavailable to the router until every declared artifact is present and
verified. `remove_registration` removes metadata only and never deletes model
files.


## Early-access model management CLI

The `neon-models` command is an early-access management surface backed by
`ModelManager`. It supports read-only catalogue listing, explicit
`download <model-id> <artifact-filename>`, integrity verification, and
metadata-only unregistration. Listing never downloads weights. A model is
reported as runnable only after all declared artifacts are registered and
verified. The native model-management surface is still to be built.


### Quick start for the early-access CLI

From the repository's `ai/` directory, install the package and list the curated
catalogue:

```bash
python -m pip install .
neon-models list
```

A model download is an explicit command, never a startup side effect:

```bash
neon-models download qwen3-4b-q4-k-m Qwen3-4B-Q4_K_M.gguf
neon-models verify qwen3-4b-q4-k-m
```

Install llama.cpp separately, then configure `NEON_LLAMA_SERVER` to point to
the already-installed `llama-server` executable before launching Neon. The
model is not run merely because it has been downloaded; it must be fully
registered, selected by the router and admitted by the current resource policy.


## Native model-management integration contract

The early-access CLI supports a machine-readable catalogue snapshot:

```bash
neon-models list --json
```

The response is versioned (`schema_version: 1`) and includes curated model
metadata, capability labels, runtime/license information, artifact filenames,
sizes and checksums, plus installed/verified/missing-artifact state. It does not
expose artifact download URLs to the native surface. The Rust
`PythonModelManager` validates this snapshot and checks every requested model
ID and artifact filename against a fresh catalogue response before starting a
download child process. The caller can poll that process while keeping its UI
responsive. No arbitrary URL or model-provided command crosses this boundary.

The native Windows Layer Dock now opens a model library screen that shows
catalogue entries and installation state and returns an explicit selection of
the next missing artifact. The Rust harness validates the selection against a
fresh JSON snapshot before launching the downloader as a child process.
Download progress currently appears in the application's console; in-surface
progress, cancellation and completion feedback remain to be implemented. The
CLI is still the underlying installer and can also be used directly.


## Live local-runtime resource telemetry

The local llama.cpp adapter exposes a point-in-time `resource_usage()`
measurement while a model server is running. The dependency-free telemetry
reports resident memory (working-set/RSS), virtual or private memory, and
cumulative CPU time for the inference process. Linux uses procfs; Windows uses
the native process memory and timing APIs. The method returns no measurement
when no local model is loaded.

These measurements are observable runtime data, not yet an enforcement
mechanism. Sampled CPU utilization, memory-limit enforcement, GPU telemetry
and representative-device benchmarks remain future work. Catalogue estimates
must not be presented as measured resource usage.
