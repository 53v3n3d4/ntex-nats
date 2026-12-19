use crate::response::NatsResponse;

use ntex::http::StatusCode;
use std::convert::Infallible;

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
        match *self {}
    }
}

impl<St> NatsResponseError<St> for serde_json::Error {
    fn status_code(&self) -> StatusCode {
        StatusCode::BAD_REQUEST
    }

    fn error_response(&self, _: &St) -> NatsResponse {
        NatsResponse::BadRequest().body(self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use bytes::Bytes;
    use ntex::http::StatusCode;
    use std::fmt;

    #[derive(Debug)]
    struct DefaultError(&'static str);

    impl fmt::Display for DefaultError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    impl<St> NatsResponseError<St> for DefaultError {}

    #[derive(Debug)]
    struct CustomStatusError;

    impl fmt::Display for CustomStatusError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "unauthorized access")
        }
    }

    impl<St> NatsResponseError<St> for CustomStatusError {
        fn status_code(&self) -> StatusCode {
            StatusCode::UNAUTHORIZED
        }
    }

    #[test]
    fn test_default_nats_response_error_behavior() {
        let err = DefaultError("something went wrong");
        assert_eq!(
            <DefaultError as NatsResponseError<()>>::status_code(&err),
            StatusCode::INTERNAL_SERVER_ERROR
        );

        let res = err.error_response(&());
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(res.payload, Bytes::from_static(b"something went wrong"));
    }

    #[test]
    fn test_custom_status_code_uses_default_error_response() {
        let err = CustomStatusError;
        let res = err.error_response(&"custom-state");

        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(res.payload, Bytes::from_static(b"unauthorized access"));
    }

    #[test]
    fn test_from_nats_response_error_for_nats_response() {
        let err = DefaultError("converted error");
        let res: NatsResponse = err.into();

        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(res.payload, Bytes::from_static(b"converted error"));
    }

    #[test]
    fn test_serde_json_error_impl() {
        let json_err = serde_json::from_str::<u32>("not_a_number").unwrap_err();
        assert_eq!(
            <serde_json::Error as NatsResponseError<()>>::status_code(&json_err),
            StatusCode::BAD_REQUEST
        );

        let res = json_err.error_response(&());
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        assert!(!res.payload.is_empty());
    }

    #[test]
    fn test_infallible_implements_nats_response_error() {
        fn assert_error_impl<St, T: NatsResponseError<St>>() {}
        assert_error_impl::<(), Infallible>();
        assert_error_impl::<String, Infallible>();
    }
}
