$ErrorActionPreference = "Stop"
Set-Location -LiteralPath (Join-Path $PSScriptRoot "..")
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --iterations 200000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode burst --iterations 1000 --burst-size 128 --bus-capacity 32
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode concurrent --producers 4 --iterations 10000 --bus-capacity 256 --max-batch 64
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode scheduled --iterations 10000 --burst-size 64 --bus-capacity 1024 --preload-percent 80
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode ports --iterations 2000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode memory --iterations 2000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode maintenance --iterations 100
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode maintenance-batch --iterations 20 --batch-size 8
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode maintenance-journal --iterations 20 --batch-size 8
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode maintenance-journal-compact --iterations 20 --journal-tasks 50000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode goals --iterations 20000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode attention --iterations 20000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --release -p fasti-bench -- --mode decision --iterations 20000
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# M24 sandbox+learning 20,000 次烟测：行动数/学习更新数必须与迭代数同量级。
# 若 bench 仍是 Runtime 空转模式（计数停留在个位数/低十位），明确失败并报告主控，不得判通过。
$sandboxOut = Join-Path $env:TEMP "fasti-m24-sandbox-verify.txt"
& cargo run --release -p fasti-bench -- --mode sandbox --iterations 20000 | Tee-Object -FilePath $sandboxOut
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$sandboxText = Get-Content -LiteralPath $sandboxOut -Raw
if ($sandboxText -notmatch '(?m)^iterations=20000$') {
  Write-Error "SANDBOX SMOKE: 输出缺少 iterations=20000"
  exit 1
}
$actions = 0
$updates = 0
$am = [regex]::Matches($sandboxText, 'sandbox_actions=(\d+)')
if ($am.Count) { $actions = [int64]$am[$am.Count - 1].Groups[1].Value }
$um = [regex]::Matches($sandboxText, 'learning_updates=(\d+)')
if ($um.Count) { $updates = [int64]$um[$um.Count - 1].Groups[1].Value }
if ($actions -lt 2000 -or $updates -lt 2000) {
  Write-Error "SANDBOX SMOKE: sandbox_actions=$actions learning_updates=$updates 未与 iterations=20000 同量级（阈值 2000），疑似 Runtime 空转模式，停止并报告主控"
  exit 1
}
Write-Host "SANDBOX SMOKE: iterations=20000 sandbox_actions=$actions learning_updates=$updates OK"
Remove-Item -LiteralPath $sandboxOut -ErrorAction SilentlyContinue

cargo build --release -p fasti-maintenance --bins
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\maintenance_client.py --self-test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\bench-python-maintenance.py --self-test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\maintenance_resilience.py self-test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\bench-python-maintenance.py --iterations 200 --warmup 20 --batch-size 8
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\bench-python-ipc.py --self-test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python .\scripts\bench-python-ipc.py --iterations 1000 --warmup 100
exit $LASTEXITCODE
