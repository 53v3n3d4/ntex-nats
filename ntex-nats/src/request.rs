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
