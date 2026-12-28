$ErrorActionPreference = "Stop"
$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) {
    throw "Python 3.11+ is required. Install Python and ensure 'python' is on PATH, then run this launcher again."
}

$root = $PSScriptRoot
$executable = Join-Path $root "neon.exe"
$pythonPackage = Join-Path $root "python"
if (-not (Test-Path $executable)) {
    throw "neon.exe is missing. Extract the complete Neon Windows package before launching."
}
if (-not (Test-Path (Join-Path $pythonPackage "neon_ai"))) {
    throw "The bundled Neon AI package is missing. Re-extract the complete package."
}

$env:NEON_PYTHON = $python.Source
$env:NEON_AI_PACKAGE_DIR = $pythonPackage

Write-Host ""
Write-Host "Neon — The Intelligent Layer for Computing"
Write-Host "The Layer Dock will open. Choose Manage local models to install a model explicitly."
Write-Host "No model weights or inference runtime are installed by this launcher."
Write-Host ""

& $executable
exit $LASTEXITCODE
