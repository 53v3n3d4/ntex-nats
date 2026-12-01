use async_nats::HeaderMap;
use async_nats::header::{IntoHeaderName, IntoHeaderValue};
use bytes::{Bytes, BytesMut};
use ntex::http::StatusCode;

pub struct NatsResponse {
    pub status: StatusCode,
    pub headers: Option<HeaderMap>,
    pub payload: Bytes,
}

// impl NatsResponse {
//     pub fn build(status: StatusCode, payload: impl Into<Bytes>) -> Self {
//         Self {
//             status,
//             headers: None,
//             payload: payload.into(),
//         }
//     }

//     pub fn ok(payload: impl Into<Bytes>) -> Self {
//         Self {
//             status: StatusCode::OK,
//             headers: None,
//             payload: payload.into(),
//         }
//     }

//     pub fn header<K: IntoHeaderName, V: IntoHeaderValue>(
//         mut self,
//         key: K,
//         value: V,
//     ) -> Self {
//         let headers = self.headers.get_or_insert_with(HeaderMap::new);
//         headers.insert(key, value);
//         self
//     }

//     pub fn headers(mut self, new_headers: HeaderMap) -> Self {
//         let headers = self.headers.get_or_insert_with(HeaderMap::new);
//         for (k, values) in new_headers.iter() {
//             for v in values {
//                 headers.append(k.clone(), v.clone());
//             }
//         }
//         self
//     }
// }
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
        NatsResponse::Ok() // Empty 200 OK response
    }
}

// pub trait Responder {
//     fn respond_to(self) -> NatsResponse;
// }

// impl<T: Into<NatsResponse>> Responder for T {
//     fn respond_to(self) -> NatsResponse {
//         self.into()
//     }
// }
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
