# Optional detail tiles

This standalone Rust server adds tracks, paths and waterways at zooms 12 and 13 by merging public OpenFreeMap zoom-14 tiles. The map demo works without it. It does not include trail-grade, account, route, activity or photo services.

From the repository root, with a current stable Rust toolchain installed:

```sh
cargo run --release --manifest-path server/Cargo.toml
```

Then use the demo with `?detail=http://localhost:8787`. The server binds to `127.0.0.1:8787` by default. It serves only `/tiles/detail/v1/{z}/{x}/{y}.pbf`, where `z` is 12 or 13 and coordinates are within the tile grid. Public tile responses allow cross-origin reads. It has no authentication or personal data store.

Configuration uses optional environment variables. No keys are needed.

| Variable | Default | Purpose |
| --- | --- | --- |
| `TOPO_DETAIL_BIND` | `127.0.0.1:8787` | Listen address |
| `TOPO_DETAIL_CACHE` | `.cache/detail` | Disk cache directory, relative to the working directory |
| `TOPO_TILE_CACHE_BYTES` | `2147483648` | Cache byte budget |
| `TOPO_TILE_MISS_RATE` | `20` | Global cache misses per second |
| `TOPO_TILE_MISS_BURST` | `200` | Global cache miss burst |

The upstream is fixed to OpenFreeMap. The server follows no redirects, limits upstream tile size to 4 MiB, uses at most eight concurrent upstream requests, and caps zoom-14 requests at 20,000 per UTC day. Completed tiles remain fresh for seven days. Failed refreshes can serve expired tiles, and unavailable tiles return 204 with a short retry cache header. The daily counter is in memory and resets when the process restarts. Deploy behind a reverse proxy with appropriate traffic limits for your deployment.

```sh
cargo test --manifest-path server/Cargo.toml
cargo fmt --manifest-path server/Cargo.toml --check
cargo clippy --manifest-path server/Cargo.toml --all-targets -- -D warnings
```

Tests use local synthetic vector tiles and a local fake upstream. They cover retained layers and properties, child geometry placement, partial upstream failures, cache reuse, stale fallback, upstream URL validation, daily budgets, request coordinates, cache disk budgets and miss rate limits.

The server code is covered by the repository's MIT licence. Tile data and map design retain their separate terms and attributions. See the root README and third-party notices.
