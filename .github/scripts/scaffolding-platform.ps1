$ErrorActionPreference = 'Stop'

$root = Join-Path $env:RUNNER_TEMP ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $archive = Join-Path $root 'scaffolding.zip'
    $fixture = Join-Path $root 'scaffolding'
    git archive --format=zip --output="$archive" HEAD Cargo.toml Cargo.lock justfile LICENSE tools
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Expand-Archive -LiteralPath $archive -DestinationPath $fixture
    $manifest = Join-Path $fixture 'Cargo.toml'
    (Get-Content -Raw $manifest) -replace '(?m)^members = .*', 'members = ["tools/catalog"]' |
        Set-Content $manifest
    Push-Location $fixture
    try {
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
