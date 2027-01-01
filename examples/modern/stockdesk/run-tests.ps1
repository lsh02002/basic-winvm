# Run from anywhere; all tests execute from the basic-winvm project root.
$ErrorActionPreference = "Stop"
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot "../../..")).Path
Push-Location $projectRoot
try {
    $actual = @(cargo run --quiet -- examples/modern/stockdesk/selftest.bas)
    $code = $LASTEXITCODE
    $actual | Write-Output
    if ($code -ne 0) {
        throw "Modern self-test failed (exit $code)."
    }

    $expected = @(Get-Content (Join-Path $PSScriptRoot "expected-selftest.txt"))
    $diff = Compare-Object -ReferenceObject $expected -DifferenceObject $actual -SyncWindow 0
    if ($diff) {
        $diff | Format-Table | Out-Host
        throw "Modern self-test output differs from the expected results."
    }
    Write-Host "[OK] All 33 checks and expected output" -ForegroundColor Green

    $menuOutput = @(Get-Content (Join-Path $PSScriptRoot "menu-input.txt") |
        cargo run --quiet -- examples/modern/stockdesk/main.bas)
    $code = $LASTEXITCODE
    if ($code -ne 0) { throw "Scripted menu failed (exit $code)." }
    $menuText = $menuOutput -join "`n"
    foreach ($part in @("Remaining stock: 12", "Session total: 376.5",
                        "[ERROR] Insufficient stock", "Goodbye.")) {
        if (-not $menuText.Contains($part)) {
            $menuOutput | Write-Output
            throw "Scripted menu missing: $part"
        }
    }
    Write-Host "[OK] Scripted menu" -ForegroundColor Green

    $legacy = @(cargo run --quiet -- --legacy examples/modern/stockdesk/legacy_smoke.bas)
    if ($LASTEXITCODE -ne 0 -or ($legacy -join "`n") -ne "14") {
        throw "Legacy smoke test failed: $legacy"
    }
    Write-Host "[OK] Legacy keyword compatibility (14)" -ForegroundColor Green
} finally {
    Pop-Location
}
