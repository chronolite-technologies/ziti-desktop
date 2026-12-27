# End-to-end test on Windows: start ziti-edge-tunnel without identities from an
# elevated shell and run the ignored pipe tests against it.
# Needs an elevated shell (the GitHub runner is one) and a Rust toolchain.
$ErrorActionPreference = 'Stop'

$TunnelVersion = '1.22.1'
$TunnelSha256 = 'd83e020bacf4617ed2d7ab0d347a19184bb7c55ce2c3004ccf53f183a8c86615'

$work = Join-Path $env:RUNNER_TEMP 'zd-e2e'
if (-not $env:RUNNER_TEMP) { $work = Join-Path $env:TEMP 'zd-e2e' }
New-Item -ItemType Directory -Force -Path $work, "$work\ids" | Out-Null

$zip = "$work\tunnel.zip"
Invoke-WebRequest -UseBasicParsing -OutFile $zip `
  "https://github.com/openziti/ziti-tunnel-sdk-c/releases/download/v$TunnelVersion/ziti-edge-tunnel-Windows_x86_64.zip"
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
if ($hash -ne $TunnelSha256) { throw "checksum mismatch for tunnel.zip: $hash" }
Expand-Archive -Force -Path $zip -DestinationPath "$work\bin"

Write-Host '== start ziti-edge-tunnel run'
$tunnel = Start-Process -PassThru -NoNewWindow `
  -FilePath "$work\bin\ziti-edge-tunnel.exe" `
  -ArgumentList 'run', '--identity-dir', "$work\ids", '--verbose', '3' `
  -RedirectStandardOutput "$work\tunnel.log" -RedirectStandardError "$work\tunnel.err"

try {
  Push-Location (Join-Path $PSScriptRoot '..\..\src-tauri')
  cargo test --locked -- --ignored --test-threads 1 e2e_windows_
  $code = $LASTEXITCODE
  Pop-Location
} finally {
  if (-not $tunnel.HasExited) { Stop-Process -Id $tunnel.Id -Force }
  Write-Host '== tunnel log (tail)'
  Get-Content -Tail 40 "$work\tunnel.log", "$work\tunnel.err" -ErrorAction SilentlyContinue
}
exit $code
