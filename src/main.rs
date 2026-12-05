use radarr_mcp::config::Config;
use radarr_mcp::radarr::client::RadarrClient;
use radarr_mcp::registry::{Ctx, CtxInner};
use radarr_mcp::server::{build_registry, RadarrServer};
use rmcp::ServiceExt;

#[tokio::main]
async fn main() {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    let ctx = Ctx::new(CtxInner {
        client: RadarrClient::new(&config.base_url, &config.api_key),
    });
    let server = RadarrServer::new(build_registry(ctx));
    let result = async {
        let running = server.serve(rmcp::transport::stdio()).await?;
        running.waiting().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    if let Err(e) = result {
        eprintln!("Failed to start radarr-mcp: {e}");
        std::process::exit(1);
    }
}
