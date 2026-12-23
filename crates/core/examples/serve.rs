//! The local server alone, without Tauri (no WebKit/GTK needed to build it):
//!   cargo run -p openblocks-core --example serve -- 47990
//! `scripts/preview.sh` uses it when the `openblocks` command is not installed.
use openblocks_core::{http, AppState};

fn main() {
    let port = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(openblocks_core::DEFAULT_PORT);
    let rt = tokio::runtime::Runtime::new().expect("tokio");
    rt.block_on(async move {
        let (listener, real) = http::bind(port).await.expect("no free port");
        println!("OpenBlocks server at http://127.0.0.1:{real}/");
        http::serve(AppState::new(), listener, real)
            .await
            .expect("server");
    });
}
