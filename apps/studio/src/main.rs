#[cfg(not(target_arch = "wasm32"))]
fn resolve_static_dir() -> std::path::PathBuf {
    std::env::var("BOHAT_STATIC_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let candidate1 = exe_dir.join("dist-wasm");
            let candidate2 = exe_dir.join("../libexec/dist-wasm");
            if candidate1.exists() {
                candidate1
            } else if candidate2.exists() {
                candidate2
            } else {
                std::path::PathBuf::from("apps/studio/dist")
            }
        })
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let default_port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6130);
    let static_dir = resolve_static_dir();

    if args.iter().any(|a| a == "--server") {
        if let Err(err) = rustflow_server::run_server_sync(rustflow_server::ServerConfig {
            host: "0.0.0.0".to_string(),
            port: default_port,
            static_dir,
        }) {
            eprintln!("server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    // Zero-crate Desktop Mode: bind local server on ephemeral port & launch native app window
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind local desktop port");
    let local_port = listener.local_addr().expect("local_addr").port();
    let url = format!("http://127.0.0.1:{local_port}");
    println!("Bohat Draw.io Desktop (100% Pure Rust std) running at {url}");

    let _ = std::process::Command::new("google-chrome")
        .arg(format!("--app={url}"))
        .spawn()
        .or_else(|_| {
            std::process::Command::new("chromium")
                .arg(format!("--app={url}"))
                .spawn()
        })
        .or_else(|_| std::process::Command::new("xdg-open").arg(&url).spawn());

    if let Err(err) = rustflow_server::run_server_with_listener(
        listener,
        rustflow_server::ServerConfig {
            host: "127.0.0.1".to_string(),
            port: local_port,
            static_dir,
        },
    ) {
        eprintln!("desktop server error: {err}");
        std::process::exit(1);
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
