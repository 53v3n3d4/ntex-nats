use crate::endpoint::NatsEndpoint;
use crate::request::NatsRequest;
use crate::response::NatsResponse;
use crate::service::{BoxedNatsService, NatsServiceFactory};

use ntex::service::{Middleware, Service, boxed};
use std::marker::PhantomData;
use std::rc::Rc;

/// A NATS application builder for registering services and middleware.
///
/// ```rust
/// use ntex::http::StatusCode;
/// use ntex_nats::app::App;
/// use ntex_nats::error::NatsResponseError;
/// use ntex_nats::request::NatsRequest;
/// use ntex_nats::response::NatsResponse;
/// use ntex_nats_macros::subject;
///
/// #[derive(Debug)]
/// struct MyError;
///
/// impl std::fmt::Display for MyError {
///     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         write!(f, "error")
///     }
/// }
///
/// impl<St> NatsResponseError<St> for MyError {
///     fn error_response(&self, _: &St) -> NatsResponse {
///         NatsResponse::InternalServerError()
///     }
/// }
///
/// #[subject("health.ping")]
/// async fn ping(_req: NatsRequest) -> Result<NatsResponse, MyError> {
///     Ok(NatsResponse::Ok().body("pong"))
/// }
///
/// let app = App::<()>::new().service(ping);
/// ```
pub struct App<St = ()> {
    pub services: Vec<Box<dyn NatsServiceFactory<St>>>,
    wrappers: Vec<MiddlewareWrapper<St>>,
    _st: PhantomData<St>,
}

impl<St: 'static> App<St> {
    pub fn new() -> Self {
        Self {
            services: Vec::new(),
            wrappers: Vec::new(),
            _st: PhantomData,
        }
    }

    pub fn middleware<M>(mut self, mw: M) -> Self
    where
        M: Middleware<BoxedNatsService<St>, ()> + 'static,
        M::Service: Service<St, NatsRequest, Res = NatsResponse, Error = ()> + 'static,
    {
        let mw = Rc::new(mw);
        self.wrappers
            .push(Rc::new(move |svc: BoxedNatsService<St>| {
                // Note: In ntex-service 5.9.0, `mw.create` takes `(&(), svc)`!
                boxed::service(mw.create(&(), svc))
            }));
        self
    }

    // pub fn service<E: NatsEndpoint<St> + 'static>(mut self, endpoint: E) -> Self {
    //     self.services.push(endpoint.into_factory());
    //     self
    // }
    pub fn service<E: NatsEndpoint<St> + 'static>(mut self, endpoint: E) -> Self {
        self.services.extend(endpoint.into_factories());
        self
    }

    pub(crate) fn wrap_service(&self, mut svc: BoxedNatsService<St>) -> BoxedNatsService<St> {
        for wrapper in self.wrappers.iter().rev() {
            svc = wrapper(svc);
        }
        svc
    }
}

impl<St: 'static> Default for App<St> {
    fn default() -> Self {
        Self::new()
    }
}

pub type MiddlewareWrapper<St = ()> = Rc<dyn Fn(BoxedNatsService<St>) -> BoxedNatsService<St>>;
