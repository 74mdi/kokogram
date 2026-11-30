cd "$(dirname "$0")/..";  rm -f /tmp/b.db*
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB=/tmp/b.db target/release/kokogram-server >/tmp/srv.log 2>&1 &
SP=$!
sleep 1; echo "idle RSS: $(grep VmRSS /proc/$SP/status)"
H='Content-Type: application/json'; U=http://127.0.0.1:18080
reg(){ curl -s -m 10 -H "$H" -d "{\"username\":\"$1\",\"password\":\"password123\"}" $U/api/register; }
TA=$(reg alice | sed 's/.*"token":"\([a-f0-9]*\)".*/\1/'); TB=$(reg bob | sed 's/.*"token":"\([a-f0-9]*\)".*/\1/')
echo "short username -> $(curl -s -m 10 -o /dev/null -w '%{http_code}' -H "$H" -d '{"username":"ab","password":"password123"}' $U/api/register)"
echo "dup case -> $(curl -s -m 10 -o /dev/null -w '%{http_code}' -H "$H" -d '{"username":"ALICE","password":"password123"}' $U/api/register)"
SID=$(curl -s -m 10 -H "Authorization: Bearer $TA" -H "$H" -d '{"name":"home"}' $U/api/servers | sed 's/.*:\([0-9]*\)}/\1/')
CODE=$(curl -s -m 10 -X POST -H "Authorization: Bearer $TA" $U/api/servers/$SID/invites | sed 's/.*"code":"\([a-f0-9]*\)".*/\1/')
curl -s -m 10 -H "Authorization: Bearer $TB" -H "$H" -d "{\"code\":\"$CODE\"}" $U/api/join; echo
CID=$(curl -s -m 10 -H "Authorization: Bearer $TA" $U/api/state | sed 's/.*"channels":\[{"id":\([0-9]*\).*/\1/'); echo "channel $CID"
echo "after register RSS: $(grep VmRSS /proc/$SP/status)"
timeout 60 target/release/examples/bench ws://127.0.0.1:18080/ws $TA $TB $CID 120
echo "after bench: $(grep VmRSS /proc/$SP/status) $(grep VmHWM /proc/$SP/status)"
curl -s -m 10 -H "Authorization: Bearer $TA" "$U/api/channels/$CID/messages?limit=1"; echo
kill $SP; cat /tmp/srv.log
