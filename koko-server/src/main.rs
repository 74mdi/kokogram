use koko_server::{router, AppState};
use std::sync::Arc;

// glibc grows its mmap threshold after the first big free, which would keep Argon2's 19 MiB
// buffers in the heap forever. Pinning the threshold returns them to the OS after each hash.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn pin_malloc() {
    extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
    }
    const M_MMAP_THRESHOLD: i32 = -3;
    // SAFETY: mallopt only sets allocator tunables and is called before any threads start.
    unsafe {
        mallopt(M_MMAP_THRESHOLD, 128 * 1024);
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn pin_malloc() {}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    pin_malloc();
    let bind = koko_core::env_var("KOKO_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let path = koko_core::env_var("KOKO_DB").unwrap_or_else(|_| "koko.db".into());
    let trust_proxy = koko_core::env_var("KOKO_TRUST_PROXY").map(|v| v == "1").unwrap_or(false);
    // After the Cord to Koko rename the default file is koko.db: move an old cord.db (and WAL files) next to it once.
    let p = std::path::Path::new(&path);
    if p.file_name().is_some_and(|n| n == "koko.db") {
        match koko_core::migrate_legacy_path(&p.with_file_name("cord.db"), p) {
            Ok(true) => eprintln!("koko-server: renamed cord.db to koko.db"),
            Ok(false) => {}
            Err(e) => eprintln!("koko-server: could not rename cord.db to koko.db: {e}"),
        }
    }
    let db = match koko_db::Db::open(&path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot open database {path}: {e:?}");
            std::process::exit(1);
        }
    };
    let cors = koko_core::env_var("KOKO_CORS_ORIGIN").unwrap_or_default();
    let state = Arc::new(AppState::new(db, trust_proxy).with_cors(&cors));
    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind {bind}: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("koko-server listening on {bind}, database {path}");
    let app = router(state).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let _ = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
}
