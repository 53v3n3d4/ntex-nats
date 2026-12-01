use crate::request::{FromRequest, NatsRequest};

use bytes::Bytes;
use serde::de::DeserializeOwned;
use std::convert::Infallible;

pub struct Json<T>(pub T);

impl<T> Json<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<St, T: DeserializeOwned> FromRequest<St> for Json<T> {
    type Error = serde_json::Error;

    async fn from_request(_st: &St, req: &NatsRequest) -> Result<Self, Self::Error> {
        let data = serde_json::from_slice(&req.message.payload)?;
        Ok(Json(data))
    }
}

impl<St> FromRequest<St> for Bytes {
    type Error = Infallible;

    async fn from_request(_st: &St, req: &NatsRequest) -> Result<Self, Self::Error> {
        Ok(req.message.payload.clone())
    }
}
