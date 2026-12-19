mod app;
mod endpoint;
mod error;
mod request;
mod response;
mod scope;
mod server;
mod service;
mod tests;
mod types;

pub use crate::app::App;
pub use crate::error::NatsResponseError;
pub use crate::request::{FromRequest, NatsRequest};
pub use crate::response::NatsResponse;
pub use crate::scope::scope;
pub use crate::server::Server;
pub use crate::types::Json;

pub use ntex_nats_macros::subject;

#[doc(hidden)]
pub mod __private {
    pub use crate::endpoint::NatsEndpoint;
    pub use crate::request::FromRequest;
    pub use crate::service::{HandlerEntry, NatsServiceFactory};
}
