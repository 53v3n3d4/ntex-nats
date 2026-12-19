use crate::error::NatsResponseError;

use ntex::util::Extensions;
use std::cell::{Ref, RefCell, RefMut};
use std::convert::Infallible;
use std::rc::Rc;

#[derive(Clone)]
pub struct NatsRequest {
    pub message: async_nats::Message,
    pub client: async_nats::Client,
    pub extensions: Rc<RefCell<Extensions>>,
}

impl NatsRequest {
    pub fn extensions(&self) -> Ref<'_, Extensions> {
        self.extensions.borrow()
    }

    pub fn extensions_mut(&self) -> RefMut<'_, Extensions> {
        self.extensions.borrow_mut()
    }
}

pub trait FromRequest<St = ()>: Sized {
    type Error: NatsResponseError<St>;

    fn from_request(
        st: &St,
        req: &NatsRequest,
    ) -> impl std::future::Future<Output = Result<Self, Self::Error>>;
}

impl<St> FromRequest<St> for NatsRequest {
    type Error = Infallible;

    async fn from_request(_st: &St, req: &NatsRequest) -> Result<Self, Self::Error> {
        Ok(req.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_utils::mock_request;

    use bytes::Bytes;

    #[ntex::test]
    async fn test_nats_request_extensions_insert_get_and_overwrite() {
        let req = mock_request(Bytes::from_static(b"hello")).await;

        assert!(req.extensions().get::<String>().is_none());

        req.extensions_mut().insert("trace-18".to_string());
        assert_eq!(
            req.extensions().get::<String>().map(String::as_str),
            Some("trace-18")
        );

        req.extensions_mut().insert("trace-19".to_string());
        assert_eq!(
            req.extensions().get::<String>().map(String::as_str),
            Some("trace-19")
        );
    }

    #[ntex::test]
    async fn test_nats_request_clone_shares_extensions_rc() {
        let req = mock_request(Bytes::from_static(b"hello")).await;
        let cloned = req.clone();

        cloned.extensions_mut().insert(99_usize);
        assert_eq!(req.extensions().get::<usize>(), Some(&99_usize));

        req.extensions_mut().insert(true);
        assert_eq!(cloned.extensions().get::<bool>(), Some(&true));
    }

    #[ntex::test]
    async fn test_nats_request_from_request_preserves_message_fields_and_state() {
        let mut req = mock_request(Bytes::from_static(b"payload-data")).await;
        req.message.subject = "orders.created".into();
        req.message.reply = Some("_INBOX.reply.1".into());

        let mut headers = async_nats::HeaderMap::new();
        headers.insert(
            "traceparent",
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
        );
        req.message.headers = Some(headers);

        req.extensions_mut().insert("user-12".to_string());

        let custom_state = String::from("app-state");
        let extracted = NatsRequest::from_request(&custom_state, &req)
            .await
            .expect("NatsRequest extraction is infallible");

        assert_eq!(extracted.message.subject.as_str(), "orders.created");
        assert_eq!(
            extracted.message.reply.as_ref().map(|s| s.as_str()),
            Some("_INBOX.reply.1")
        );
        assert_eq!(
            extracted.message.payload,
            Bytes::from_static(b"payload-data")
        );
        assert_eq!(
            extracted
                .message
                .headers
                .as_ref()
                .and_then(|h| h.get("traceparent"))
                .map(|v| v.as_str()),
            Some("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01")
        );
        assert_eq!(
            extracted.extensions().get::<String>().map(String::as_str),
            Some("user-12")
        );
    }
}
