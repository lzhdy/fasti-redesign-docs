$ErrorActionPreference = "Stop"
Set-Location -LiteralPath (Join-Path $PSScriptRoot "..")
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --iterations 200000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode burst --iterations 1000 --burst-size 128 --bus-capacity 32
exit $LASTEXITCODE
