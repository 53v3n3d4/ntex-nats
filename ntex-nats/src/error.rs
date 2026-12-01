use crate::response::NatsResponse;

use ntex::http::StatusCode;
use std::convert::Infallible;

// pub trait NatsResponseError<St = ()>: std::fmt::Debug + std::fmt::Display {
//     fn error_response(&self, _: &St) -> NatsResponse;
// }
pub trait NatsResponseError<St = ()>: std::fmt::Debug + std::fmt::Display {
    fn status_code(&self) -> StatusCode {
        StatusCode::INTERNAL_SERVER_ERROR
    }

    fn error_response(&self, _: &St) -> NatsResponse {
        NatsResponse::new(self.status_code()).body(self.to_string())
    }
}

// Convert any NatsResponseError<()> into a NatsResponse
impl<T: NatsResponseError<()>> From<T> for NatsResponse {
    fn from(err: T) -> Self {
        err.error_response(&())
    }
}

impl<St> NatsResponseError<St> for Infallible {
    fn error_response(&self, _: &St) -> NatsResponse {
        match *self {} // Unreachable at runtime
    }
}

// For Json<T> extraction failures (returns 400 Bad Request)
impl<St> NatsResponseError<St> for serde_json::Error {
    fn status_code(&self) -> StatusCode {
        StatusCode::BAD_REQUEST
    }

    fn error_response(&self, _: &St) -> NatsResponse {
        NatsResponse::BadRequest().body(self.to_string())
    }
}
