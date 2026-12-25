//! Optional standalone server. Only public map tiles are cached.
mod detail;
mod tilecache;

mod task {
    #[cfg(test)]
    pub use tokio::task::spawn;
    pub use tokio::task::spawn_blocking;
    pub use tokio::time::timeout;
}

mod helpers {
    use axum::{
        http::StatusCode,
        response::{IntoResponse, Response},
    };
    pub const RETRY_SOON: &str = "max-age=15";
    pub fn digits(s: &str, max: usize) -> Option<u32> {
        let canonical = s == "0" || !s.starts_with('0');
        (!s.is_empty() && canonical && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    }
    pub async fn not_found() -> Response {
        (StatusCode::NOT_FOUND, "no such tile").into_response()
    }
}

fn client(builder: reqwest::ClientBuilder) -> reqwest::Client {
    builder
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(4))
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("RouteTrip-Topo/0.1 (public map detail cache)")
        .build()
        .expect("HTTP client")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use axum::{Router, routing::get};
    use std::{path::PathBuf, sync::Arc};
    let bind = std::env::var("TOPO_DETAIL_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let cache = PathBuf::from(
        std::env::var("TOPO_DETAIL_CACHE").unwrap_or_else(|_| ".cache/detail".into()),
    );
    let detail = detail::Detail::new(
        client(reqwest::Client::builder()),
        detail::PLANET.into(),
        Arc::new(tilecache::TileCache::from_env(cache)),
    );
    let app = Router::new()
        .route("/tiles/detail/{version}/{z}/{x}/{file}", get(detail::tile))
        .fallback(helpers::not_found)
        .with_state(Arc::new(detail))
        .layer(axum::middleware::from_fn(cors));
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("RouteTrip Topo detail server listening on {bind}");
    axum::serve(listener, app).await?;
    Ok(())
}

/// This endpoint serves public map tiles. It accepts no credentials or user data.
async fn cors(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
        axum::http::HeaderValue::from_static("*"),
    );
    response
}
