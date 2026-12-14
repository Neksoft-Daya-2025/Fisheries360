param([switch]$Check)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$previousRustup = $env:RUSTUP_HOME
$previousCargo = $env:CARGO_HOME
try {
    $localCargo = Join-Path $PSScriptRoot '.tools/cargo/bin/cargo.exe'
    if (Test-Path -LiteralPath $localCargo) {
        $env:RUSTUP_HOME = Join-Path $PSScriptRoot '.tools/rustup'
        $env:CARGO_HOME = Join-Path $PSScriptRoot '.tools/cargo'
        $cargoCommand = $localCargo
    } else {
        $cargoCommand = (Get-Command cargo -ErrorAction Stop).Source
    }
    if ($Check) {
        & $cargoCommand test --bin fisheries360
        if ($LASTEXITCODE -ne 0) { throw 'Rust checks failed.' }
        & node --check help.js
        if ($LASTEXITCODE -ne 0) { throw 'Team documentation syntax check failed.' }
        & node --check app.js
        if ($LASTEXITCODE -ne 0) { throw 'Dashboard syntax check failed.' }
        & node --check erp.js
        if ($LASTEXITCODE -ne 0) { throw 'ERP module syntax check failed.' }
        & node --check enterprise.js
        if ($LASTEXITCODE -ne 0) { throw 'Enterprise UI syntax check failed.' }
        & node --check commerce.js
        if ($LASTEXITCODE -ne 0) { throw 'Commerce UI syntax check failed.' }
        & node --check onboarding.js
        if ($LASTEXITCODE -ne 0) { throw 'Onboarding syntax check failed.' }
        & node --check monitoring.js
        if ($LASTEXITCODE -ne 0) { throw 'Monitoring UI syntax check failed.' }
        & node --check management.js
        if ($LASTEXITCODE -ne 0) { throw 'Management UI syntax check failed.' }
        & node --check finance.js
        if ($LASTEXITCODE -ne 0) { throw 'Finance UI syntax check failed.' }
        & node smoke.cjs
        if ($LASTEXITCODE -ne 0) { throw 'Frontend contract checks failed.' }
    } else {
        Write-Host 'Fisheries 360 will be available at http://127.0.0.1:3600. Press Ctrl+C to stop.'
        & $cargoCommand run
        if ($LASTEXITCODE -ne 0) { throw 'Fisheries 360 could not start.' }
    }
} finally {
    $env:RUSTUP_HOME = $previousRustup
    $env:CARGO_HOME = $previousCargo
    Pop-Location
}
