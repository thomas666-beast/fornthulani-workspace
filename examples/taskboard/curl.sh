#!/usr/bin/env bash
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8080}"
EMAIL="${EMAIL:-demo@example.com}"
PASSWORD="${PASSWORD:-hunter2hunter2}"

PASS=0
FAIL=0
ok() { echo "  ok $1"; PASS=$((PASS+1)); }
no() { echo "  FAIL $1"; FAIL=$((FAIL+1)); }
status() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
jget() { python3 -c "import sys,json;print(json.load(sys.stdin)$1)" 2>/dev/null || echo ""; }

echo "== Hello =="
S=$(status "$BASE/hello"); [[ "$S" == "200" ]] && ok "GET /hello" || no "GET /hello ($S)"
S=$(status -X POST "$BASE/echo" -H 'content-type: application/json' -d '{"message":"hi"}')
[[ "$S" == "200" ]] && ok "POST /echo" || no "POST /echo ($S)"
S=$(status -X POST "$BASE/echo" -H 'content-type: text/plain' -d 'hi')
[[ "$S" == "415" ]] && ok "POST /echo (not json) -> 415" || no "POST /echo not json ($S)"

echo "== Login =="
S=$(status -X POST "$BASE/login" -H 'content-type: application/json' -d '{"email":"wrong@x.io","password":"xxxxxxxx"}')
[[ "$S" == "401" ]] && ok "POST /login (bad creds)" || no "POST /login bad ($S)"

LOGIN=$(curl -s -X POST "$BASE/login" -H 'content-type: application/json' \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\"}")
TOKEN=$(echo "$LOGIN" | jget "['token']")
[[ -n "$TOKEN" ]] && ok "POST /login (good creds)" || no "POST /login good"

echo "== Me =="
S=$(status "$BASE/me"); [[ "$S" == "401" ]] && ok "GET /me (no token)" || no "GET /me no token ($S)"
S=$(status "$BASE/me" -H "Authorization: Bearer $TOKEN")
[[ "$S" == "200" ]] && ok "GET /me (with token)" || no "GET /me with token ($S)"

echo "== Timestamps =="
ME=$(curl -s "$BASE/me" -H "Authorization: Bearer $TOKEN")
CREATED=$(echo "$ME" | jget "['created_at']")
[[ -n "$CREATED" ]] && ok "created_at populated" || no "created_at empty"

echo "== Logging =="
[[ -f storage/logs/app.log ]] && ok "app.log exists" || no "app.log missing"
[[ -f storage/logs/auth.log ]] && ok "auth.log exists" || no "auth.log missing"

echo
echo "Passed: $PASS  Failed: $FAIL"
[[ $FAIL -eq 0 ]] || exit 1
