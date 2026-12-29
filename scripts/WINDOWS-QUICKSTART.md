# Neon Windows Quickstart

This early MVP package targets 64-bit Windows 10/11.

## 1. Requirements

- Windows 10 or 11, x64.
- Python 3.11 or newer on PATH.
- Internet access only when you explicitly download a model or choose a hosted provider.
- For local reasoning, an independently installed llama-server executable from llama.cpp.

Neon does not install model weights, inference runtimes, or hosted services for you.

## 2. Launch

1. Extract Neon-windows-x86_64.zip to a normal folder.
2. Double-click **launch-neon.vbs**.

This starts the native GUI executable without opening a terminal. The PowerShell launcher remains available for development and diagnostics:

~~~powershell
.\launch-neon.ps1
~~~

The floating Layer Dock opens above the desktop. Select the compact **···** control to open model management, inspect the catalogue and explicitly download a model. The first catalogue entry is a baseline candidate; its resource estimate has not yet been benchmarked on a range of ordinary computers.

## 3. Configure local reasoning

Install a compatible llama-server build separately, then configure its executable path before launching (the PowerShell example is for development use):

~~~powershell
$env:NEON_MODEL_MODE = "local"
$env:NEON_LLAMA_SERVER = "C:\path\to\llama-server.exe"
.\launch-neon.ps1
~~~

Neon starts the local server only when a planning task needs it, binds it to loopback, and unloads it after the configured idle interval. The model must be fully downloaded and verified in Neon's model library before it can be selected. The default model memory budget is 4 GiB, with a 1.5 GiB system-memory reserve. These are initial safeguards, not a hardware benchmark guarantee.

Optional local settings include NEON_MODEL_THREADS, NEON_MODEL_CONTEXT_SIZE, NEON_MAX_MODEL_MEMORY_MB, NEON_RESERVE_MEMORY_MB and NEON_MODEL_IDLE_TIMEOUT_SECONDS.

## 4. Configure an explicitly hosted reasoning endpoint

Hosted inference is never selected automatically. To use an OpenAI-compatible endpoint, set all required values explicitly:

~~~powershell
$env:NEON_MODEL_MODE = "hosted"
$env:NEON_MODEL = "your-model-id"
$env:NEON_BASE_URL = "https://your-provider.example/v1"
$env:NEON_API_KEY = "your-key"
.\launch-neon.ps1
~~~

Do not put API keys in source files or commit them. Hosted requests leave the computer and are subject to the selected provider's data handling policies.

## 5. Optional accessibility observation

By default, Neon observes only metadata for the window you select. If you
intentionally want it to inspect the selected window's control layout and
allowlisted control labels, enable this for the current PowerShell session:

~~~powershell
$env:NEON_ENABLE_ACCESSIBILITY = "1"
.\launch-neon.ps1
~~~

Neon displays a notice when this is enabled. Observation is limited to the
selected window, 64 controls and four levels. It does not read editable field
values, document text, or password labels. Accessible control labels may
still contain private information, so leave this disabled unless that
observation is needed. Remove the setting or launch Neon from a fresh environment to return to metadata-only behavior.

## 6. Current MVP boundaries

The connected desktop workflow currently supports selecting a visible window, proposing a typed focus_window or minimize_window action, reviewing and approving the plan, and independently verifying the resulting window state. Minimizing is reversible by focusing the same window again. Other goals are rejected rather than converted into arbitrary commands.

Voice and Conversation are visible Layer Dock modes but are not wired to live capabilities yet. Neon does not currently read screen contents, inspect accessibility trees, type into applications, click controls, or manipulate files. The model library is available from the Layer Dock; download progress and cancellation are not yet surfaced in the native UI; this is a known usability gap being addressed separately.

Neon runs as a native GUI process and writes diagnostic messages to `%LOCALAPPDATA%\\Neon\\logs\\neon.log`; it does not require a console window for normal launch.

The package is an early MVP build, not a signed installer. Windows SmartScreen may display an unknown-publisher warning. Review the source and build provenance before running software from any source.
