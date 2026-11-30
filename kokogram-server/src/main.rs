use kokogram_server::{router, AppState};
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
    let bind = kokogram_core::env_var("KOKOGRAM_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let path = kokogram_core::env_var("KOKOGRAM_DB").unwrap_or_else(|_| "kokogram.db".into());
    let trust_proxy = kokogram_core::env_var("KOKOGRAM_TRUST_PROXY").map(|v| v == "1").unwrap_or(false);
    // After the Cord to Kokogram rename the default file is kokogram.db: move an old cord.db (and WAL files) next to it once.
    let p = std::path::Path::new(&path);
    if p.file_name().is_some_and(|n| n == "kokogram.db") {
        match kokogram_core::migrate_legacy_path(&p.with_file_name("cord.db"), p) {
            Ok(true) => eprintln!("kokogram-server: renamed cord.db to kokogram.db"),
            Ok(false) => {}
            Err(e) => eprintln!("kokogram-server: could not rename cord.db to kokogram.db: {e}"),
        }
    }
    let db = match kokogram_db::Db::open(&path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot open database {path}: {e:?}");
            std::process::exit(1);
        }
    };
    let cors = kokogram_core::env_var("KOKOGRAM_CORS_ORIGIN").unwrap_or_default();
    let state = Arc::new(AppState::new(db, trust_proxy).with_cors(&cors));
    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind {bind}: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("kokogram-server listening on {bind}, database {path}");
    let app = router(state).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let _ = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
}
