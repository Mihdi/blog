use blog_api::{config::Config, mail, metrics, routes, seed, state::App};
use std::net::SocketAddr;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx::postgres::notice=warn".into()),
        )
        .init();
    let config = Config::from_env()?;
    let (addr, metrics_addr) = (config.addr, config.metrics_addr);
    let app = App::start(config).await?;

    tokio::spawn(mail::deliver_forever(app.clone()));
    tokio::spawn(metrics::measure_forever(app.clone()));
    let metrics_listener = TcpListener::bind(metrics_addr).await?;
    tokio::spawn(async move { axum::serve(metrics_listener, metrics::router()).await });

    let listener = TcpListener::bind(addr).await?;
    tokio::spawn(seed::run(app.clone()));
    tracing::info!(%addr, %metrics_addr, "listening");
    axum::serve(
        listener,
        routes::router(app).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

async fn shutdown() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("SIGTERM can be listened to");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
