# ntex-nats

<p align="left">
    <a href="https://github.com/53v3n3d4/ntex-nats/actions/workflows/ci.yml"><img src="https://github.com/53v3n3d4/ntex-nats/actions/workflows/ci.yml/badge.svg" alt="build status"></a>
    <a href="https://crates.io/crates/ntex-nats"><img src="https://shields.io" alt="crates.io"></a>
    <a href="https://docs.rs/ntex-nats"><img src="https://docs.rs" alt="docs.rs"></a>
    <a href="https://nats.io/download/"><img src="https://img.shields.io/badge/nats_server- 2.15.3-green" alt="nats compatibility"></a>
    <a href="https://github.com/nats-io/nats.rs"><img src="https://img.shields.io/badge/async--nats- 0.53.0-green" alt="async-nats compatibility"></a>
    <a href="https://rust-lang.org/"><img src="https://img.shields.io/badge/rustc- 1.98-yellow" alt="rust compatibility"></a>
    <a href="https://github.com/ntex-rs/ntex"><img src="https://img.shields.io/badge/ntex- 4.13.1-yellow" alt="ntex compatibility"></a>
</p>

A NATS server runner built on `ntex-service` and `async-nats`. It subscribes to NATS queue groups to handle incoming requests and publish replies, bringing an `ntex`-style API (`App`, `Scope`, `#[subject]`, middleware, extractors, and `AppState`) to NATS services.

## Quick Start

Add `ntex-nats` to your `Cargo.toml`:

```toml
[dependencies]
async-nats = "0.53.0"
ntex = "4.13.1"

ntex-nats = "0.1.1"
serde = { version = "1.0", features = ["derive"] }
tokio-util = "0.7.20"
```

### Example Application

```rust
use std::convert::Infallible;
use ntex_nats::{App, FromRequest, Json, NatsRequest, NatsResponse, Server, scope};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
struct AppState {
    service_name: String,
}

impl FromRequest<AppState> for AppState {
    type Error = Infallible;

    async fn from_request(st: &AppState, _req: &NatsRequest) -> Result<Self, Self::Error> {
        Ok(st.clone())
    }
}

#[derive(Deserialize)]
struct EchoRequest {
    message: String,
}

#[derive(Serialize)]
struct EchoResponse {
    service: String,
    reply: String,
}

// Subscribes to "rpc.demo"
#[ntex_nats::subject("")]
async fn health() -> NatsResponse {
    NatsResponse::Ok().body("OK")
}

// Subscribes to "rpc.demo.echo"
#[ntex_nats::subject("echo")]
async fn echo(state: AppState, body: Json<EchoRequest>) -> NatsResponse {
    let req = body.into_inner();
    NatsResponse::Ok().json(&EchoResponse {
        service: state.service_name,
        reply: req.message,
    })
}

#[ntex::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = async_nats::connect("nats://127.0.0.1:4222").await?;
    let token = CancellationToken::new();

    let state = AppState {
        service_name: "demo-worker".to_string(),
    };

    Server::new(client, "my-workers", 2)
        .run(
            token,
            state,
            || {
                App::new().service(
                    scope::<AppState>("rpc.demo")
                        .service(health)
                        .service(echo),
                )
            },
        )
        .await?;

    Ok(())
}
```

## License

MIT license ([LICENSE-MIT](LICENSE))  
