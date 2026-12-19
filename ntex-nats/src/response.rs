use async_nats::HeaderMap;
use async_nats::header::{IntoHeaderName, IntoHeaderValue};
use bytes::{Bytes, BytesMut};
use ntex::http::StatusCode;

#[derive(Debug)]
pub struct NatsResponse {
    pub status: StatusCode,
    pub headers: Option<HeaderMap>,
    pub payload: Bytes,
}

impl NatsResponse {
    pub fn new(status: StatusCode) -> Self {
        Self {
            status,
            headers: None,
            payload: Bytes::new(),
        }
    }

    #[allow(non_snake_case)]
    pub fn Ok() -> Self {
        Self::new(StatusCode::OK)
    }

    #[allow(non_snake_case)]
    pub fn BadRequest() -> Self {
        Self::new(StatusCode::BAD_REQUEST)
    }

    #[allow(non_snake_case)]
    pub fn InternalServerError() -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR)
    }

    pub fn body(mut self, payload: impl Into<Bytes>) -> Self {
        self.payload = payload.into();
        self
    }

    pub fn header<K: IntoHeaderName, V: IntoHeaderValue>(mut self, key: K, value: V) -> Self {
        self.headers_mut().insert(key, value);
        self
    }

    pub fn headers(&self) -> Option<&HeaderMap> {
        self.headers.as_ref()
    }

    pub fn headers_mut(&mut self) -> &mut HeaderMap {
        self.headers.get_or_insert_with(HeaderMap::new)
    }

    // pub fn json<T: serde::Serialize>(mut self, value: &T) -> Result<Self, serde_json::Error> {
    //     self.payload = serde_json::to_vec(value)?.into();
    //     Ok(self)
    // }
    pub fn json<T: serde::Serialize>(mut self, value: &T) -> Self {
        match serde_json::to_vec(value) {
            Ok(bytes) => {
                self.payload = bytes.into();
                self
            }
            Err(err) => {
                log::error!("Failed to serialize JSON response: {err}");
                NatsResponse::InternalServerError().body(err.to_string())
            }
        }
    }

    /// Returns the response status code.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// Returns mutable access to the response status code.
    pub fn status_mut(&mut self) -> &mut StatusCode {
        &mut self.status
    }
}

// NatsResponse conversions
impl From<Bytes> for NatsResponse {
    fn from(payload: Bytes) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<BytesMut> for NatsResponse {
    fn from(payload: BytesMut) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<Vec<u8>> for NatsResponse {
    fn from(payload: Vec<u8>) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<&'static [u8]> for NatsResponse {
    fn from(payload: &'static [u8]) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<String> for NatsResponse {
    fn from(payload: String) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<&'static str> for NatsResponse {
    fn from(payload: &'static str) -> Self {
        NatsResponse::Ok().body(payload)
    }
}

impl From<()> for NatsResponse {
    fn from(_: ()) -> Self {
        NatsResponse::Ok()
    }
}

pub trait Responder<St = ()> {
    fn respond_to(self, st: &St) -> NatsResponse;
}

// Direct NatsResponse
impl<St> Responder<St> for NatsResponse {
    fn respond_to(self, _: &St) -> NatsResponse {
        self
    }
}

impl<St, T, E> Responder<St> for Result<T, E>
where
    T: Responder<St>,
    E: crate::error::NatsResponseError<St>,
{
    fn respond_to(self, st: &St) -> NatsResponse {
        match self {
            Ok(res) => res.respond_to(st),
            Err(err) => err.error_response(st),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::NatsResponseError;

    use bytes::{Bytes, BytesMut};
    use ntex::http::StatusCode;
    use serde::{Deserialize, Serialize};
    use std::fmt;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct SampleJson {
        id: u32,
        label: String,
    }

    #[derive(Debug)]
    struct DummyError(&'static str);

    impl fmt::Display for DummyError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    impl<St> NatsResponseError<St> for DummyError {
        fn error_response(&self, _: &St) -> NatsResponse {
            NatsResponse::BadRequest().body(self.0)
        }
    }

    #[test]
    fn test_response_constructors_and_status_mut() {
        let mut res = NatsResponse::Ok();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.headers().is_none());
        assert!(res.payload.is_empty());

        *res.status_mut() = StatusCode::CREATED;
        assert_eq!(res.status(), StatusCode::CREATED);

        assert_eq!(NatsResponse::BadRequest().status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            NatsResponse::InternalServerError().status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn test_response_body_and_headers() {
        let res = NatsResponse::Ok()
            .header("x-trace-id", "trace-20")
            .body("hello");

        assert_eq!(res.payload, Bytes::from_static(b"hello"));
        assert_eq!(
            res.headers()
                .and_then(|h| h.get("x-trace-id"))
                .map(|v| v.as_str()),
            Some("trace-20")
        );
    }

    #[test]
    fn test_response_json_valid_and_error() {
        let input = SampleJson {
            id: 7,
            label: "ok".to_string(),
        };
        let res = NatsResponse::Ok().json(&input);
        assert_eq!(res.status(), StatusCode::OK);

        let decoded: SampleJson = serde_json::from_slice(&res.payload).unwrap();
        assert_eq!(decoded, input);

        let mut invalid_map = std::collections::BTreeMap::new();
        invalid_map.insert((1, 2), "value");

        let err_res = NatsResponse::Ok().json(&invalid_map);
        assert_eq!(err_res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!err_res.payload.is_empty());
    }

    #[test]
    fn test_from_conversions() {
        assert_eq!(
            NatsResponse::from(Bytes::from_static(b"b")).payload,
            Bytes::from_static(b"b")
        );
        assert_eq!(
            NatsResponse::from(BytesMut::from(&b"bm"[..])).payload,
            Bytes::from_static(b"bm")
        );
        assert_eq!(
            NatsResponse::from(vec![1u8, 2, 3]).payload,
            Bytes::from_static(&[1, 2, 3])
        );
        assert_eq!(
            NatsResponse::from(&b"slice"[..]).payload,
            Bytes::from_static(b"slice")
        );
        assert_eq!(
            NatsResponse::from(String::from("str_owned")).payload,
            Bytes::from_static(b"str_owned")
        );
        assert_eq!(
            NatsResponse::from("str_static").payload,
            Bytes::from_static(b"str_static")
        );

        let unit_res = NatsResponse::from(());
        assert_eq!(unit_res.status(), StatusCode::OK);
        assert!(unit_res.payload.is_empty());
    }

    #[test]
    fn test_responder_direct_and_result() {
        let direct = NatsResponse::Ok().body("direct").respond_to(&());
        assert_eq!(direct.status(), StatusCode::OK);
        assert_eq!(direct.payload, Bytes::from_static(b"direct"));

        let ok_res: Result<NatsResponse, DummyError> = Ok(NatsResponse::Ok().body("ok"));
        let responded_ok = ok_res.respond_to(&());
        assert_eq!(responded_ok.status(), StatusCode::OK);
        assert_eq!(responded_ok.payload, Bytes::from_static(b"ok"));

        let err_res: Result<NatsResponse, DummyError> = Err(DummyError("invalid input"));
        let responded_err = err_res.respond_to(&());
        assert_eq!(responded_err.status(), StatusCode::BAD_REQUEST);
        assert_eq!(responded_err.payload, Bytes::from_static(b"invalid input"));
    }
}
