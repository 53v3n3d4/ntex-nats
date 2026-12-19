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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_utils::mock_request;

    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct TestPayload {
        id: u64,
        name: String,
    }

    #[ntex::test]
    async fn test_json_extractor_valid_payload() {
        let expected = TestPayload {
            id: 17,
            name: "ntex-nats".to_string(),
        };
        let raw = serde_json::to_vec(&expected).unwrap();
        let req = mock_request(raw).await;

        let extracted = Json::<TestPayload>::from_request(&(), &req)
            .await
            .expect("should deserialize valid JSON");

        assert_eq!(extracted.into_inner(), expected);
    }

    #[ntex::test]
    async fn test_json_extractor_invalid_json_returns_error() {
        let req = mock_request(b"{ invalid json".as_slice()).await;

        let result = Json::<TestPayload>::from_request(&(), &req).await;
        assert!(result.is_err());
    }

    #[ntex::test]
    async fn test_json_extractor_empty_payload_returns_error() {
        let req = mock_request(Bytes::new()).await;

        let result = Json::<TestPayload>::from_request(&(), &req).await;
        assert!(result.is_err());
    }

    #[ntex::test]
    async fn test_bytes_extractor_returns_cloned_payload() {
        let raw = Bytes::from_static(b"\x01\x02\x03raw-binary");
        let req = mock_request(raw.clone()).await;

        let extracted = Bytes::from_request(&(), &req)
            .await
            .expect("Bytes extraction is infallible");

        assert_eq!(extracted, raw);
    }

    #[ntex::test]
    async fn test_nats_request_extractor_clones_request_and_shares_extensions() {
        let req = mock_request(Bytes::from_static(b"ping")).await;
        req.extensions_mut().insert(123u32);

        let extracted = NatsRequest::from_request(&(), &req)
            .await
            .expect("NatsRequest extraction is infallible");

        assert_eq!(extracted.message.payload, Bytes::from_static(b"ping"));
        assert_eq!(extracted.extensions().get::<u32>(), Some(&123u32));
    }
}
