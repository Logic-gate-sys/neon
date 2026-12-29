param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot "..\dist")
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$stage = Join-Path $env:TEMP ("neon-package-" + [guid]::NewGuid().ToString("N"))
$pythonCommand = Get-Command python -ErrorAction SilentlyContinue
if (-not $pythonCommand) {
    throw "Python 3.11 or newer is required to assemble the AI runtime package."
}

try {
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $stage "python") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $stage "ui") -Force | Out-Null
    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

    Push-Location $repoRoot
    try {
        Push-Location (Join-Path $repoRoot "surface\ui")
        try {
            npm install
            if ($LASTEXITCODE -ne 0) { throw "Could not install the Neon surface UI dependencies." }
            npm run build
            if ($LASTEXITCODE -ne 0) { throw "The Neon React surface UI failed to build." }
        }
        finally {
            Pop-Location
        }

        cargo build --release -p neon-harness --features windows-desktop --bin neon
        if ($LASTEXITCODE -ne 0) { throw "The Neon Windows executable failed to build." }

        & $pythonCommand.Source -m pip install --no-deps --target (Join-Path $stage "python") (Join-Path $repoRoot "ai")
        if ($LASTEXITCODE -ne 0) { throw "Could not package the Neon AI Python module." }

        Copy-Item (Join-Path $repoRoot "target\release\neon.exe") (Join-Path $stage "neon.exe")
        Copy-Item (Join-Path $repoRoot "surface\ui\dist\*") (Join-Path $stage "ui") -Recurse -Force
        Copy-Item (Join-Path $PSScriptRoot "launch-neon.ps1") $stage
        Copy-Item (Join-Path $PSScriptRoot "launch-neon.vbs") $stage
        Copy-Item (Join-Path $repoRoot "README.md") $stage
        Copy-Item (Join-Path $repoRoot "docs\roadmap.md") $stage
        Copy-Item (Join-Path $PSScriptRoot "WINDOWS-QUICKSTART.md") $stage

        $archive = Join-Path $OutputDirectory "Neon-windows-x86_64.zip"
        if (Test-Path $archive) { Remove-Item $archive -Force }
        Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $archive -CompressionLevel Optimal
        Write-Host "Created $archive"
    }
    finally {
        Pop-Location
    }
}
finally {
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
}
