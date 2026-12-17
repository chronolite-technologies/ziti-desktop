#!/usr/bin/env bash
# End-to-end test: local OpenZiti quickstart network, ziti-edge-tunnel run-host,
# then the ignored Rust e2e tests against the daemon IPC socket. Linux x86_64 only.
set -euo pipefail

ZITI_VERSION=2.0.9
ZITI_SHA256=630b08e9ae6a3d0e2d95397983fd53794edc4b1f413efbcd03b50869f1fd3c7c
TUNNEL_VERSION=1.22.1
TUNNEL_SHA256=406a2f03f6d26026dbfab734e81252461dad45f696da64c6b4da3e7fa9d89584

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
bin="$work/bin"
mkdir -p "$bin"
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

fetch() { # url sha256 target
  curl -fsSL -o "$3" "$1"
  echo "$2  $3" | sha256sum -c -
}

echo "== download pinned binaries"
fetch "https://github.com/openziti/ziti/releases/download/v${ZITI_VERSION}/ziti-linux-amd64-${ZITI_VERSION}.tar.gz" "$ZITI_SHA256" "$work/ziti.tgz"
tar -xzf "$work/ziti.tgz" -C "$bin" ziti
fetch "https://github.com/openziti/ziti-tunnel-sdk-c/releases/download/v${TUNNEL_VERSION}/ziti-edge-tunnel-Linux_x86_64.zip" "$TUNNEL_SHA256" "$work/tunnel.zip"
python3 -c 'import sys,zipfile; zipfile.ZipFile(sys.argv[1]).extract("ziti-edge-tunnel", sys.argv[2])' "$work/tunnel.zip" "$bin"
chmod +x "$bin/ziti" "$bin/ziti-edge-tunnel"
ziti="$bin/ziti"

echo "== start quickstart network"
"$ziti" edge quickstart --home "$work/qs" --ctrl-address 127.0.0.1 --router-address 127.0.0.1 \
  --ctrl-port 1280 --router-port 3022 >"$work/quickstart.log" 2>&1 &
pids+=($!)
for _ in $(seq 120); do
  "$ziti" edge login 127.0.0.1:1280 -u admin -p admin -y >/dev/null 2>&1 && break
  sleep 1
done
"$ziti" edge login 127.0.0.1:1280 -u admin -p admin -y >/dev/null

echo "== create identities and service"
"$ziti" edge create identity e2e-client -a e2e-clients -o "$work/client.jwt" >/dev/null
"$ziti" edge create identity e2e-host -a e2e-hosts -o "$work/host.jwt" >/dev/null
"$ziti" edge enroll "$work/host.jwt" -o "$work/host.json" >/dev/null
"$ziti" edge create config e2e-intercept intercept.v1 \
  '{"protocols":["tcp"],"addresses":["e2e.ziti"],"portRanges":[{"low":80,"high":80}]}' >/dev/null
"$ziti" edge create config e2e-host host.v1 '{"protocol":"tcp","address":"127.0.0.1","port":8080}' >/dev/null
"$ziti" edge create service e2e-service --configs e2e-intercept,e2e-host >/dev/null
"$ziti" edge create service-policy e2e-dial Dial --identity-roles '#e2e-clients' --service-roles '@e2e-service' >/dev/null
"$ziti" edge create service-policy e2e-bind Bind --identity-roles '#e2e-hosts' --service-roles '@e2e-service' >/dev/null
"$ziti" edge create edge-router-policy e2e-erp --identity-roles '#all' --edge-router-roles '#all' >/dev/null
"$ziti" edge create service-edge-router-policy e2e-serp --service-roles '#all' --edge-router-roles '#all' >/dev/null

echo "== start ziti-edge-tunnel run-host"
mkdir -p "$work/identities"
cp "$work/host.json" "$work/identities/"
"$bin/ziti-edge-tunnel" run-host -I "$work/identities" >"$work/tunnel.log" 2>&1 &
pids+=($!)
socket=/tmp/.ziti/ziti-edge-tunnel.sock
for _ in $(seq 30); do [ -S "$socket" ] && break; sleep 1; done
[ -S "$socket" ] || { tail -50 "$work/tunnel.log"; exit 1; }

echo "== run e2e tests"
status=0
(cd "$repo/src-tauri" && ZD_E2E_SOCKET="$socket" ZD_E2E_JWT="$work/client.jwt" ZD_E2E_SERVICE=e2e-service \
  cargo test -- --ignored e2e_ --test-threads 1) || status=$?
if [ "$status" -ne 0 ]; then
  echo "== tunnel log tail"; tail -50 "$work/tunnel.log"
  echo "== quickstart log tail"; tail -20 "$work/quickstart.log"
fi
exit "$status"
