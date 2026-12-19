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
/// use ntex_nats::{App, NatsRequest, NatsResponse, NatsResponseError, subject};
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate as ntex_nats;
    use crate::response::NatsResponse;
    use crate::scope::scope;
    use crate::tests::test_utils::mock_request;

    use bytes::Bytes;
    use ntex::service::{Pipeline, fn_layer};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[crate::subject("health")]
    async fn health_handler() -> NatsResponse {
        NatsResponse::Ok().body("healthy")
    }

    #[crate::subject("ping")]
    async fn ping_handler() -> NatsResponse {
        NatsResponse::Ok().body("pong")
    }

    #[test]
    fn test_app_registers_handlers_and_scopes() {
        let app = App::<()>::default()
            .service(health_handler)
            .service(scope("api").service(ping_handler));

        let subjects: Vec<&str> = app.services.iter().map(|s| s.subject()).collect();
        assert_eq!(subjects, vec!["health", "api.ping"]);
    }

    #[ntex::test]
    async fn test_app_middleware_wrapping_order() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let o1 = order.clone();
        let o2 = order.clone();

        let app = App::<()>::new()
            .middleware(fn_layer(async move |req: NatsRequest, srv| {
                o1.borrow_mut().push("outer_before");
                let res = srv.call(req).await?;
                o1.borrow_mut().push("outer_after");
                Ok(res)
            }))
            .middleware(fn_layer(async move |req: NatsRequest, srv| {
                o2.borrow_mut().push("inner_before");
                let res = srv.call(req).await?;
                o2.borrow_mut().push("inner_after");
                Ok(res)
            }))
            .service(health_handler);

        let wrapped = app.wrap_service(app.services[0].create_service());
        let svc = Pipeline::new((), wrapped);

        let _res = svc.call(mock_request(Bytes::new()).await).await.unwrap();

        assert_eq!(
            *order.borrow(),
            vec![
                "outer_before",
                "inner_before",
                "inner_after",
                "outer_after"
            ]
        );
    }
}
