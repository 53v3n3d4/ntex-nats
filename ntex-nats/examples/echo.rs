use ntex_nats::app::App;
use ntex_nats::request::{FromRequest, NatsRequest};
use ntex_nats::response::NatsResponse;
use ntex_nats::scope::scope;
use ntex_nats::server::Server;
use ntex_nats::types::Json;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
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
        .run(token, state, || {
            App::new().service(scope::<AppState>("rpc.demo").service(health).service(echo))
        })
        .await?;

    Ok(())
}
