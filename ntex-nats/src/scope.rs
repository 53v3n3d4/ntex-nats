use crate::app::MiddlewareWrapper;
use crate::endpoint::NatsEndpoint;
use crate::request::NatsRequest;
use crate::response::NatsResponse;
use crate::service::{BoxedNatsService, NatsServiceFactory};

use ntex::service::{Middleware, Service, boxed};
use std::marker::PhantomData;
use std::rc::Rc;

/// A group of NATS endpoints sharing a common subject prefix and middleware.
///
/// ```rust
/// use ntex::http::StatusCode;
/// use ntex_nats::app::App;
/// use ntex_nats::error::NatsResponseError;
/// use ntex_nats::request::NatsRequest;
/// use ntex_nats::response::NatsResponse;
/// use ntex_nats::scope::scope;
/// use ntex_nats_macros::subject;
///
/// # #[derive(Debug)]
/// # struct MyError;
/// # impl std::fmt::Display for MyError {
/// #     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "error") }
/// # }
/// # impl<St> NatsResponseError<St> for MyError {
/// #     fn error_response(&self, _: &St) -> NatsResponse {
/// #         NatsResponse::InternalServerError()
/// #     }
/// # }
///
/// #[subject("get")]
/// async fn get_user(_req: NatsRequest) -> Result<NatsResponse, MyError> {
///     Ok(NatsResponse::Ok().body("user_data"))
/// }
///
/// let users_scope = scope("users").service(get_user);
///
/// let app = App::<()>::new().service(
///     scope("api.v1").service(users_scope)
/// );
/// ```
pub struct Scope<St = ()> {
    pub prefix: String,
    pub services: Vec<Box<dyn NatsServiceFactory<St>>>,
    pub wrappers: Vec<MiddlewareWrapper<St>>,
    _st: PhantomData<St>,
}

pub fn scope<St: 'static>(prefix: impl Into<String>) -> Scope<St> {
    Scope {
        prefix: prefix.into().trim_matches('.').to_string(),
        services: Vec::new(),
        wrappers: Vec::new(),
        _st: PhantomData,
    }
}

impl<St: 'static> Scope<St> {
    pub fn middleware<M>(mut self, mw: M) -> Self
    where
        M: Middleware<BoxedNatsService<St>, ()> + 'static,
        M::Service: Service<St, NatsRequest, Res = NatsResponse, Error = ()> + 'static,
    {
        let mw = Rc::new(mw);
        self.wrappers
            .push(Rc::new(move |svc: BoxedNatsService<St>| {
                boxed::service(mw.create(&(), svc))
            }));
        self
    }

    /// Register a handler or nested sub-scope inside this scope
    pub fn service<E: NatsEndpoint<St> + 'static>(mut self, endpoint: E) -> Self {
        self.services.extend(endpoint.into_factories());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as ntex_nats;
    use crate::response::NatsResponse;

    #[crate::subject("")]
    async fn root_handler() -> NatsResponse {
        NatsResponse::Ok()
    }

    #[crate::subject("echo")]
    async fn echo_handler() -> NatsResponse {
        NatsResponse::Ok()
    }

    #[crate::subject("status")]
    async fn status_handler() -> NatsResponse {
        NatsResponse::Ok()
    }

    #[test]
    fn test_scope_with_empty_subject() {
        let factories = scope::<()>("rpc.demo")
            .service(root_handler)
            .into_factories();

        let subjects: Vec<String> = factories.iter().map(|f| f.subject().to_string()).collect();
        assert_eq!(subjects, vec!["rpc.demo"]);
    }

    #[test]
    fn test_scope_multiple_handlers() {
        let factories = scope::<()>("rpc.demo")
            .service(root_handler)
            .service(echo_handler)
            .into_factories();

        let subjects: Vec<String> = factories.iter().map(|f| f.subject().to_string()).collect();
        assert_eq!(subjects, vec!["rpc.demo", "rpc.demo.echo"]);
    }

    #[test]
    fn test_nested_scopes() {
        let factories = scope::<()>("rpc")
            .service(
                scope::<()>("authn.credential")
                    .service(root_handler)
                    .service(status_handler),
            )
            .into_factories();

        let subjects: Vec<String> = factories.iter().map(|f| f.subject().to_string()).collect();
        assert_eq!(
            subjects,
            vec!["rpc.authn.credential", "rpc.authn.credential.status"]
        );
    }

    #[test]
    fn test_scope_trims_extra_dots() {
        let factories = scope::<()>("rpc.demo.")
            .service(echo_handler)
            .into_factories();

        let subjects: Vec<String> = factories.iter().map(|f| f.subject().to_string()).collect();
        assert_eq!(subjects, vec!["rpc.demo.echo"]);
    }
}
