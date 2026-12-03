#!/usr/bin/env bash
# End-to-end check of the taskboard API. Start the app first: cargo run
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8080}"
J='content-type: application/json'
pass=0; fail=0
expect() { # expect <name> <wanted status> curl-args...
  local name=$1 want=$2; shift 2
  local got; got=$(curl -s -o /tmp/tb-body -w '%{http_code}' "$@")
  if [[ "$got" == "$want" ]]; then pass=$((pass+1)); echo "  ok   $name"
  else fail=$((fail+1)); echo "  FAIL $name: got $got, want $want: $(cat /tmp/tb-body)"; fi
}
token() {
  curl -s -X POST "$BASE/login" -H "$J" -d "{\"email\":\"$1\",\"password\":\"$2\"}" |
    python3 -c 'import sys,json; print(json.load(sys.stdin)["token"])'
}
field() { python3 -c "import json; print(json.load(open('/tmp/tb-body'))$1)"; }

EMAIL="ann+$RANDOM@example.com"
PW='correct-horse-battery'
expect "register"            201 -X POST "$BASE/register" -H "$J" \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PW\",\"password_confirmation\":\"$PW\"}"
expect "register again: 422" 422 -X POST "$BASE/register" -H "$J" \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PW\",\"password_confirmation\":\"$PW\"}"

ANN=$(token "$EMAIL" "$PW")
DEMO=$(token demo@example.com hunter2hunter2)
A=(-H "authorization: Bearer $ANN" -H "$J")
D=(-H "authorization: Bearer $DEMO" -H "$J")

expect "create project"        201 -X POST "$BASE/projects" "${A[@]}" -d '{"name":"Website relaunch"}'
P=$(field '["id"]')
expect "create task"           201 -X POST "$BASE/tasks" "${A[@]}" \
  -d "{\"project_id\":$P,\"title\":\"  Write the copy \",\"priority\":2,\"due_on\":\"2026-01-15\",\"labels\":[\"content\"]}"
T=$(field '["id"]')
[[ "$(field '["title"]')" == "Write the copy" ]] && echo "  ok   observer trimmed the title"
expect "task without token: 401" 401 -X POST "$BASE/tasks" -H "$J" -d '{}'
expect "task in someone else's project: 403" 403 -X POST "$BASE/tasks" "${D[@]}" \
  -d "{\"project_id\":$P,\"title\":\"x\",\"priority\":1}"
expect "unknown project: 422"  422 -X POST "$BASE/tasks" "${A[@]}" \
  -d '{"project_id":999999,"title":"x","priority":1}'
expect "bad date: 422"         422 -X POST "$BASE/tasks" "${A[@]}" \
  -d "{\"project_id\":$P,\"title\":\"x\",\"priority\":1,\"due_on\":\"2026-02-30\"}"
expect "other user edits: 403" 403 -X PATCH "$BASE/tasks/$T" "${D[@]}" -d '{"done":true}'
expect "owner edits"           200 -X PATCH "$BASE/tasks/$T" "${A[@]}" -d '{"done":true}'
expect "clear the due date"    200 -X PATCH "$BASE/tasks/$T" "${A[@]}" -d '{"due_on":null}'
[[ "$(field '["due_on"]')" == "None" ]] && echo "  ok   due_on is now null"
expect "open tasks of project" 200 "$BASE/projects/$P/tasks?done=false"
expect "project summary"       200 "$BASE/projects/$P/summary"
[[ "$(field '["tasks_count"]')" == "1" ]] && echo "  ok   summary counts the tasks"
expect "sort by unknown column: 400" 400 "$BASE/tasks?sort=password"
expect "delete project (tasks go too)" 204 -X DELETE "$BASE/projects/$P" "${A[@]}"
expect "task is gone"          404 "$BASE/tasks/$T"

echo "passed $pass, failed $fail"
[[ $fail == 0 ]]
