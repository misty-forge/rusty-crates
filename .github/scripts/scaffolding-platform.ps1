$ErrorActionPreference = 'Stop'

$root = Join-Path $env:RUNNER_TEMP ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $archive = Join-Path $root 'scaffolding.zip'
    $fixture = Join-Path $root 'scaffolding'
    git archive --format=zip --output="$archive" HEAD Cargo.lock justfile LICENSE tools .github/fixtures/scaffolding/workspace.toml
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Expand-Archive -LiteralPath $archive -DestinationPath $fixture
    Move-Item -LiteralPath (Join-Path $fixture '.github/fixtures/scaffolding/workspace.toml') -Destination (Join-Path $fixture 'Cargo.toml')
    Push-Location $fixture
    try {
        # Refresh the archived lockfile for the fixture's reduced workspace.
        cargo check -p workspace-tasks
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        just new smoke-test-crate
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        just test smoke-test-crate
        exit $LASTEXITCODE
    } finally {
        Pop-Location
    }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
