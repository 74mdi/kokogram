KOKOGRAM - how to build and run (M1: server only; desktop/Android/web clients come in later milestones)

Requirements: Rust stable (https://rustup.rs), a C compiler (for bundled SQLite), curl.
Linux or macOS. Nothing else: no Postgres, no Redis.

1. Run the tests (16 tests: username rules, auth, delivery, resume, reconnect, rate limits)
     cargo test --workspace

2. Build the server (release: lto fat, stripped, about 2.2 MB)
     cargo build --release -p kokogram-server
   The binary is target/release/kokogram-server

3. Run the server
     KOKOGRAM_BIND=127.0.0.1:8080 KOKOGRAM_DB=kokogram.db ./target/release/kokogram-server
   KOKOGRAM_BIND   address to listen on (default 0.0.0.0:8080)
   KOKOGRAM_DB     SQLite file, WAL mode (default kokogram.db)
   KOKOGRAM_TRUST_PROXY=1  read the client IP from X-Forwarded-For (only behind your own reverse proxy)
   Health check: curl http://127.0.0.1:8080/healthz   (prints ok)

4. Try it by hand with curl (second terminal)
     U=http://127.0.0.1:8080; H='Content-Type: application/json'
     curl -s -H "$H" -d '{"username":"alice","password":"password123"}' $U/api/register
        -> {"token":"...","username":"alice"}      (usernames: 3-32 chars, a-z 0-9 _ . -)
     curl -s -H "$H" -d '{"username":"ab","password":"password123"}' $U/api/register   -> 400
     curl -s -H "Authorization: Bearer TOKEN" -H "$H" -d '{"name":"home"}' $U/api/servers
     curl -s -H "Authorization: Bearer TOKEN" $U/api/state
   Realtime is a WebSocket at /ws with MessagePack frames (see kokogram-protocol/src/lib.rs).

5. Measure RAM and latency like the report
     cargo build --release -p kokogram-server --bins --examples
     bash scripts/bench.sh
   It starts the server, registers two users, sends 120 messages and prints idle RSS,
   peak RSS and p50/p95/p99 latency.

Honest notes: v1 has no end-to-end encryption. Numbers are from a 1 CPU sandbox on loopback.
