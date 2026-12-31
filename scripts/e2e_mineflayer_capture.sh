#!/usr/bin/env bash
set -uo pipefail

usage() {
  cat <<EOF
Usage: $0 [options]

Automated integration test harness for Beryllium (Minecraft 26.4.1 server).
Starts Beryllium on localhost, captures loopback packets (tshark/tcpdump with
graceful skip), runs a Mineflayer client, tears everything down, and runs a
bounded auto-repair loop (max 3 attempts) with failure classification and a
final report.

Options:
  --port N            Beryllium game port (default: 25565, env: BERYLLIUM_PORT)
  --host H            Bind/connect host (default: localhost)
  --max-attempts N    Auto-repair attempts (default: 3, env: E2E_MAX_ATTEMPTS)
  --bin PATH          Beryllium binary path (default: target/debug/beryllium)
  --world-dir DIR     World directory (default: temp dir)
  --capture-dir DIR   pcapng/log output dir (default: temp dir)
  --log-dir DIR       server log dir (default: temp dir)
  --username N        Mineflayer username (default: E2EBot)
  --version V         Force mineflayer protocol version (env: MC_VERSION)
  --no-build          Skip cargo build (require existing binary)
  --help              Show this help

Exit codes:
  0  Mineflayer connected and spawned cleanly
  1  Attempts exhausted without a clean connection
  2  Setup/environment error (build, port, args)
EOF
}

PORT="${BERYLLIUM_PORT:-25565}"
HOST="localhost"
MAX_ATTEMPTS="${E2E_MAX_ATTEMPTS:-3}"
BERYLLIUM_BIN="${BERYLLIUM_BIN:-}"
WORLD_DIR="${E2E_WORLD_DIR:-}"
CAPTURE_DIR="${E2E_CAPTURE_DIR:-}"
LOG_DIR="${E2E_LOG_DIR:-}"
USERNAME="${E2E_USERNAME:-E2EBot}"
MC_VERSION="${MC_VERSION:-26.4.1}"
NO_BUILD=0
CAPTURE_FILE=""
CAPTURE_PID=""
CAPTURE_TOOL=""
CAPTURE_ERR=""

while [ $# -gt 0 ]; do
  case "$1" in
    --port) PORT="$2"; shift 2 ;;
    --host) HOST="$2"; shift 2 ;;
    --max-attempts) MAX_ATTEMPTS="$2"; shift 2 ;;
    --bin) BERYLLIUM_BIN="$2"; shift 2 ;;
    --world-dir) WORLD_DIR="$2"; shift 2 ;;
    --capture-dir) CAPTURE_DIR="$2"; shift 2 ;;
    --log-dir) LOG_DIR="$2"; shift 2 ;;
    --username) USERNAME="$2"; shift 2 ;;
    --version) MC_VERSION="$2"; shift 2 ;;
    --no-build) NO_BUILD=1; shift ;;
    --help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [ -z "$BERYLLIUM_BIN" ]; then
  BERYLLIUM_BIN="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/target/debug/beryllium"
fi
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLIENT_SCRIPT="$REPO_ROOT/tests/e2e/mineflayer_client.js"
CLIENT_DIR="$REPO_ROOT/tests/e2e"

log() {
  printf '[%s] %s\n' "$(date '+%Y-%m-%dT%H:%M:%SZ')" "$*"
}

err() {
  printf '[%s] ERROR: %s\n' "$(date '+%Y-%m-%dT%H:%M:%SZ')" "$*" >&2
}

ensure_built() {
  if [ "$NO_BUILD" = "1" ]; then
    if [ ! -x "$BERYLLIUM_BIN" ]; then
      err "binary not executable: $BERYLLIUM_BIN (use --no-build only with existing binary)"
      return 2
    fi
    return 0
  fi
  if [ ! -x "$BERYLLIUM_BIN" ]; then
    log "building beryllium binary"
    if ! (cd "$REPO_ROOT" && cargo build --bin beryllium --quiet 2>&1); then
      err "cargo build failed"
      return 2
    fi
  fi
  if [ ! -x "$BERYLLIUM_BIN" ]; then
    err "binary not found after build: $BERYLLIUM_BIN"
    return 2
  fi
  return 0
}

ensure_client_deps() {
  if [ ! -d "$CLIENT_DIR/node_modules/mineflayer" ]; then
    log "installing mineflayer client dependencies"
    if ! (cd "$CLIENT_DIR" && npm install --silent --no-audit --no-fund 2>&1); then
      err "npm install failed in $CLIENT_DIR"
      return 2
    fi
  fi
  return 0
}

port_listening() {
  local p="$1"
  (echo > /dev/tcp/"$HOST"/"$p") >/dev/null 2>&1
}

wait_for_port() {
  local p="$1"
  local i
  for i in $(seq 1 100); do
    if port_listening "$p"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

start_capture() {
  CAPTURE_FILE=""
  CAPTURE_PID=""
  CAPTURE_TOOL=""
  CAPTURE_ERR=""

  if command -v tshark >/dev/null 2>&1; then
    CAPTURE_FILE="$CAPTURE_DIR/capture_${PORT}.pcapng"
    tshark -i lo -f "tcp port $PORT" -w "$CAPTURE_FILE" >"$CAPTURE_DIR/tshark.err" 2>&1 &
    local tp=$!
    sleep 1
    if kill -0 "$tp" 2>/dev/null; then
      CAPTURE_PID=$tp
      CAPTURE_TOOL=tshark
      log "packet capture started: tshark -i lo -f 'tcp port $PORT' -w $CAPTURE_FILE (pid $CAPTURE_PID)"
    else
      wait "$tp" 2>/dev/null
      CAPTURE_ERR="$(cat "$CAPTURE_DIR/tshark.err" 2>/dev/null | head -5)"
      log "tshark could not capture (permissions/binary): $CAPTURE_ERR"
      CAPTURE_FILE=""
    fi
  fi

  if [ -z "$CAPTURE_PID" ] && command -v tcpdump >/dev/null 2>&1; then
    CAPTURE_FILE="$CAPTURE_DIR/capture_${PORT}.pcap"
    tcpdump -i lo -s 0 -w "$CAPTURE_FILE" "tcp port $PORT" >"$CAPTURE_DIR/tcpdump.err" 2>&1 &
    local tp=$!
    sleep 1
    if kill -0 "$tp" 2>/dev/null; then
      CAPTURE_PID=$tp
      CAPTURE_TOOL=tcpdump
      log "packet capture started: tcpdump -i lo -w $CAPTURE_FILE 'tcp port $PORT' (pid $CAPTURE_PID)"
    else
      wait "$tp" 2>/dev/null
      CAPTURE_ERR="$(cat "$CAPTURE_DIR/tcpdump.err" 2>/dev/null | head -5)"
      log "tcpdump could not capture (permissions): $CAPTURE_ERR"
      CAPTURE_FILE=""
    fi
  fi

  if [ -z "$CAPTURE_PID" ]; then
    log "WARNING: packet capture skipped — no capture tool with loopback permission (tshark/tcpdump require CAP_NET_RAW or wireshark group). Capture is non-fatal; test continues without pcapng."
    CAPTURE_FILE=""
  fi
}

stop_capture() {
  if [ -n "$CAPTURE_PID" ]; then
    kill -INT "$CAPTURE_PID" 2>/dev/null || true
    sleep 1
    kill -TERM "$CAPTURE_PID" 2>/dev/null || true
    wait "$CAPTURE_PID" 2>/dev/null || true
    log "capture stopped ($CAPTURE_TOOL pid $CAPTURE_PID)"
  fi
}

capture_summary() {
  if [ -z "$CAPTURE_FILE" ] || [ ! -f "$CAPTURE_FILE" ]; then
    echo "skipped"
    return
  fi
  if command -v tshark >/dev/null 2>&1; then
    local n
    n=$(tshark -r "$CAPTURE_FILE" -T fields -e frame.number 2>/dev/null | wc -l | tr -d ' ')
    echo "$CAPTURE_FILE ($n packets)"
  else
    echo "$CAPTURE_FILE"
  fi
}

stop_client() {
  if [ -n "${CLIENT_PID:-}" ]; then
    kill -TERM "$CLIENT_PID" 2>/dev/null || true
    sleep 1
    kill -KILL "$CLIENT_PID" 2>/dev/null || true
    wait "$CLIENT_PID" 2>/dev/null || true
    CLIENT_PID=""
  fi
}

stop_server() {
  if [ -n "${SERVER_PID:-}" ]; then
    kill -TERM "$SERVER_PID" 2>/dev/null || true
    sleep 2
    if kill -0 "$SERVER_PID" 2>/dev/null; then
      kill -KILL "$SERVER_PID" 2>/dev/null || true
    fi
    wait "$SERVER_PID" 2>/dev/null || true
    SERVER_PID=""
  fi
}

kill_orphans() {
  pkill -f "target/debug/beryllium" 2>/dev/null || true
  pkill -f "mineflayer_client.js" 2>/dev/null || true
  sleep 1
}

read_client_result() {
  local f="$1"
  CLIENT_STATUS="unknown"
  CLIENT_SPAWNED="false"
  CLIENT_CONNECTED="false"
  CLIENT_ERROR=""
  CLIENT_EXIT=""
  if [ -f "$f" ]; then
    CLIENT_STATUS=$(node -e "const r=require(process.argv[1]); console.log(r.status||'unknown')" "$f" 2>/dev/null || echo unknown)
    CLIENT_SPAWNED=$(node -e "const r=require(process.argv[1]); console.log(!!r.spawned)" "$f" 2>/dev/null || echo false)
    CLIENT_CONNECTED=$(node -e "const r=require(process.argv[1]); console.log(!!r.connected)" "$f" 2>/dev/null || echo false)
    CLIENT_ERROR=$(node -e "const r=require(process.argv[1]); console.log(r.error||'')" "$f" 2>/dev/null || echo)
    CLIENT_EXIT=$(node -e "const r=require(process.argv[1]); console.log(r.exitCode||'')" "$f" 2>/dev/null || echo)
  fi
}

classify() {
  CLASS="unknown"
  if [ "$CLIENT_SPAWNED" = "true" ]; then
    CLASS="success"
    return
  fi
  local e="${CLIENT_ERROR:-}"
  local ce="${CLIENT_EXIT:-}"
  local el
  el="$(printf '%s' "$e" | tr 'A-Z' 'a-z')"
  # Protocol/handshake mismatch takes priority: mineflayer could not negotiate
  # the server's protocol version (e.g. 26.4.1/779 not in minecraft-data).
  if printf '%s' "$el" | grep -qiE 'no data for version|not supported|partialreaderror|aggregateerror|protocol|custom_payload'; then
    CLASS="protocol"
  elif [ "$ce" = "3" ] && [ "$CLIENT_CONNECTED" = "true" ]; then
    # Connected but never spawned: handshake/login negotiation failed (protocol).
    CLASS="protocol"
  elif [ "$ce" = "3" ]; then
    CLASS="timeout"
  elif printf '%s' "$el" | grep -qiE 'econnrefused|address already in use|create_bot_error'; then
    CLASS="environment"
  elif printf '%s' "$el" | grep -qiE 'connect'; then
    CLASS="environment"
  fi
}

log_tail() {
  local f="$1"
  if [ -f "$f" ]; then
    tail -25 "$f"
  else
    echo "(no log file)"
  fi
}

cleanup() {
  stop_client
  stop_capture
  stop_server
  kill_orphans
}
trap cleanup EXIT

run_attempt() {
  local attempt="$1"
  ensure_built || return 2
  ensure_client_deps || return 2

  # Stop any leftover server/capture from the previous attempt so the port is free.
  stop_server
  stop_capture
  CAPTURE_PID=""
  CAPTURE_FILE=""
  CAPTURE_TOOL=""
  CAPTURE_ERR=""

  WORLD_DIR="${WORLD_DIR:-$(mktemp -d)}"
  CAPTURE_DIR="${CAPTURE_DIR:-$(mktemp -d)}"
  LOG_DIR="${LOG_DIR:-$(mktemp -d)}"
  mkdir -p "$WORLD_DIR" "$CAPTURE_DIR" "$LOG_DIR"

  SERVER_LOG="$LOG_DIR/server_attempt_${attempt}.log"
  BERYLLIUM_PORT="$PORT" BERYLLIUM_AUTH_MODE=offline BERYLLIUM_WORLD_DIR="$WORLD_DIR" \
    "$BERYLLIUM_BIN" > "$SERVER_LOG" 2>&1 &
  SERVER_PID=$!

  if ! wait_for_port "$PORT"; then
    stop_server
    if grep -qi "Address already in use" "$SERVER_LOG" 2>/dev/null; then
      log "attempt $attempt: port $PORT already in use (environment)"
      return 2
    fi
    log "attempt $attempt: port $PORT not listening"
    return 2
  fi
  log "attempt $attempt: beryllium listening on $HOST:$PORT (pid $SERVER_PID)"

  start_capture

  local client_result="$CAPTURE_DIR/client_result_${attempt}.json"
  local client_log="$CAPTURE_DIR/client_out_${attempt}.log"
  MC_PORT="$PORT" MC_HOST="$HOST" MC_USERNAME="$USERNAME" MC_VERSION="${MC_VERSION:-}" \
    MC_RESULT_FILE="$client_result" MC_CONNECT_TIMEOUT_MS=25000 \
    node "$CLIENT_SCRIPT" > "$client_log" 2>&1 &
  CLIENT_PID=$!
  wait "$CLIENT_PID"
  CLIENT_EXIT_CODE=$?

  stop_client
  stop_capture

  read_client_result "$client_result"
  classify

  # --- Packet / protocol debug (always runs so we can see the raw handshake) ---
  local debug_file="$CAPTURE_DIR/protocol_debug_${attempt}.json"
  MC_PORT="$PORT" MC_HOST="$HOST" MC_USERNAME="$USERNAME" MC_PROTOCOL_VERSION=779 \
    MC_DEBUG_FILE="$debug_file" MC_DEBUG_TIMEOUT_MS=15000 \
    node "$REPO_ROOT/tests/e2e/protocol_debug.js" > "$CAPTURE_DIR/protocol_debug_${attempt}.log" 2>&1 || true
  log "attempt $attempt: protocol debug written to $debug_file"

  # Analyze pcap with tshark if we captured one and tshark can read it.
  if [ -n "$CAPTURE_FILE" ] && [ -f "$CAPTURE_FILE" ] && command -v tshark >/dev/null 2>&1; then
    log "attempt $attempt: packet capture summary (tshark):"
    tshark -r "$CAPTURE_FILE" -T fields \
      -e frame.number -e frame.time_relative -e ip.src -e tcp.srcport -e ip.dst -e tcp.dstport \
      -e tcp.len -e _ws.col.Info 2>/dev/null | head -60 | while IFS=$'\t' read -r num time src sport dst dport tlen info; do
      printf '    %4s %-10s %s:%s -> %s:%s len=%s %s\n' "$num" "$time" "$src" "$sport" "$dst" "$dport" "$tlen" "$info"
    done || true
  fi

  if [ "$CLASS" = "success" ]; then
    log "attempt $attempt: Mineflayer connected and spawned cleanly"
    return 0
  fi

  log "attempt $attempt: Mineflayer did not spawn (class=$CLASS, exit=$CLIENT_EXIT_CODE)"
  log "attempt $attempt: client error: ${CLIENT_ERROR:-<none>}"
  return 1
}

apply_repair() {
  local attempt="$1"
  local prev_class="$2"
  case "$prev_class" in
    environment)
      PORT=$((PORT + 1))
      log "repair: environment/port issue — retrying on port $PORT"
      ;;
    protocol)
      log "repair: protocol/handshake mismatch on version $MC_VERSION — inspecting server log, capture, and protocol debug"
      log "--- beryllium log tail ---"
      log_tail "$LOG_DIR/server_attempt_${attempt}.log"
      log "--- protocol debug (raw handshake bytes) ---"
      if [ -f "$CAPTURE_DIR/protocol_debug_${attempt}.json" ]; then
        node -e "const d=require(process.argv[1]); console.log('sent:'+d.sent.length+' frames, received:'+d.received.length+' frames'); d.received.forEach(p=>console.log('  <- 0x'+p.packet_id.toString(16).padStart(2,'0')+' ('+p.bytes+'B)')); d.sent.forEach(p=>console.log('  -> '+p.name+' ('+p.bytes+'B)'))" "$CAPTURE_DIR/protocol_debug_${attempt}.json" 2>/dev/null || true
      fi
      if [ -n "$CAPTURE_FILE" ] && [ -f "$CAPTURE_FILE" ]; then
        log "--- capture summary ---"
        capture_summary
      fi
      log "repair note: version $MC_VERSION is the server's protocol; minecraft-data/mineflayer lacks registry data for 26.4.1."
      log "repair note: fixing requires Rust protocol/handshake code in crates/protocol (not test config). Debug files in $CAPTURE_DIR."
      ;;
    timeout)
      log "repair: connect timeout — retrying same configuration"
      ;;
    *)
      log "repair: unknown failure — retrying same configuration"
      ;;
  esac
}

final_report() {
  local overall_status="$1"
  local attempts_made="$2"
  local files_modified="${3:-none}"
  local server_log="${4:-}"
  local pcap_summary
  pcap_summary="$(capture_summary)"

  echo ""
  echo "============================================================"
  echo "E2E MINEFLAYER CAPTURE — FINAL REPORT"
  echo "============================================================"
  echo "status:        $overall_status"
  echo "attempts:      $attempts_made / $MAX_ATTEMPTS"
  echo "host:port:     $HOST:$PORT"
  echo "username:      $USERNAME"
  echo "mineflayer ver: ${MC_VERSION:-<default/ping>}"
  echo "beryllium bin: $BERYLLIUM_BIN"
  echo "world dir:     $WORLD_DIR"
  echo "capture dir:   $CAPTURE_DIR"
  echo "log dir:       $LOG_DIR"
  echo "pcapng:        $pcap_summary"
  echo "files modified: $files_modified"
  echo ""
  echo "--- beryllium log tail (last attempt) ---"
  if [ -n "$server_log" ] && [ -f "$server_log" ]; then
    tail -20 "$server_log"
  else
    echo "(no server log)"
  fi
  echo ""
  echo "--- last client error ---"
  echo "${CLIENT_ERROR:-<none>}"
  echo ""
  echo "============================================================"
}

main() {
  local attempt=0
  local overall="fail"
  local files_modified="none"
  local last_log=""

  while [ "$attempt" -lt "$MAX_ATTEMPTS" ]; do
    attempt=$((attempt + 1))
    log "=== attempt $attempt / $MAX_ATTEMPTS (port $PORT) ==="
    if run_attempt "$attempt"; then
      overall="pass"
      last_log="$LOG_DIR/server_attempt_${attempt}.log"
      break
    fi
    last_log="$LOG_DIR/server_attempt_${attempt}.log"
    apply_repair "$attempt" "$CLASS"
    if [ "$attempt" -ge "$MAX_ATTEMPTS" ]; then
      break
    fi
  done

  cleanup
  trap - EXIT

  if [ "$overall" = "pass" ]; then
    log "RESULT: PASS — Mineflayer connected and spawned cleanly on $HOST:$PORT"
  else
    log "RESULT: FAIL — Mineflayer did not connect cleanly after $attempt attempts"
  fi

  final_report "$overall" "$attempt" "$files_modified" "$last_log"

  if [ "$overall" = "pass" ]; then
    exit 0
  fi
  exit 1
}

main "$@"
