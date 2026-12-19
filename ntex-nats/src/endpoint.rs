use crate::app::MiddlewareWrapper;
use crate::scope::Scope;
use crate::service::{BoxedNatsService, NatsServiceFactory};

pub trait NatsEndpoint<St = ()> {
    fn into_factories(self) -> Vec<Box<dyn NatsServiceFactory<St>>>;
}

// Helper wrapper to prepend `"rpc.authz."` and apply scope middleware to each child factory
struct PrefixedServiceFactory<St> {
    full_subject: String,
    inner: Box<dyn NatsServiceFactory<St>>,
    wrappers: Vec<MiddlewareWrapper<St>>,
}

impl<St: 'static> NatsServiceFactory<St> for PrefixedServiceFactory<St> {
    fn subject(&self) -> &str {
        &self.full_subject
    }

    fn create_service(&self) -> BoxedNatsService<St> {
        let mut svc = self.inner.create_service();
        for wrapper in self.wrappers.iter().rev() {
            svc = wrapper(svc);
        }
        svc
    }
}

impl<St: 'static> NatsEndpoint<St> for Scope<St> {
    fn into_factories(self) -> Vec<Box<dyn NatsServiceFactory<St>>> {
        let prefix = self.prefix;
        let wrappers = self.wrappers;

        self.services
            .into_iter()
            .map(|inner| {
                let child = inner.subject().trim_start_matches('.');
                let full_subject = if prefix.is_empty() {
                    child.to_string()
                } else if child.is_empty() {
                    prefix.clone()
                } else {
                    format!("{prefix}.{child}")
                };

                Box::new(PrefixedServiceFactory {
                    full_subject,
                    inner,
                    wrappers: wrappers.clone(),
                }) as Box<dyn NatsServiceFactory<St>>
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as ntex_nats;
    use crate::request::NatsRequest;
    use crate::response::NatsResponse;
    use crate::scope::scope;
    use crate::tests::test_utils::mock_request;

    use bytes::Bytes;
    use ntex::service::{Pipeline, fn_layer};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[crate::subject(".users.get")]
    async fn leading_dot_handler() -> NatsResponse {
        NatsResponse::Ok().body("ok")
    }

    #[crate::subject("")]
    async fn empty_handler() -> NatsResponse {
        NatsResponse::Ok().body("ok")
    }

    #[crate::subject(".")]
    async fn dot_only_handler() -> NatsResponse {
        NatsResponse::Ok().body("ok")
    }

    #[crate::subject("..create")]
    async fn double_dot_handler() -> NatsResponse {
        NatsResponse::Ok().body("ok")
    }

    #[crate::subject("profile")]
    async fn profile_handler(req: NatsRequest) -> NatsResponse {
        if let Some(log) = req.extensions().get::<Rc<RefCell<Vec<&'static str>>>>() {
            log.borrow_mut().push("handler");
        }
        NatsResponse::Ok().body("done")
    }

    #[test]
    fn test_endpoint_empty_prefix_uses_trimmed_child_subject() {
        let factories = scope::<()>("")
            .service(leading_dot_handler)
            .into_factories();

        assert_eq!(factories.len(), 1);
        assert_eq!(factories[0].subject(), "users.get");
    }

    #[test]
    fn test_endpoint_empty_child_uses_prefix_only() {
        let factories = scope::<()>("rpc.users")
            .service(empty_handler)
            .into_factories();

        assert_eq!(factories.len(), 1);
        assert_eq!(factories[0].subject(), "rpc.users");
    }

    #[test]
    fn test_endpoint_both_prefix_and_child_empty() {
        let factories = scope::<()>("").service(dot_only_handler).into_factories();

        assert_eq!(factories.len(), 1);
        assert_eq!(factories[0].subject(), "");
    }

    #[test]
    fn test_endpoint_joins_prefix_and_trims_leading_child_dots() {
        let factories = scope::<()>("rpc.orders")
            .service(double_dot_handler)
            .into_factories();

        assert_eq!(factories.len(), 1);
        assert_eq!(factories[0].subject(), "rpc.orders.create");
    }

    #[ntex::test]
    async fn test_prefixed_service_factory_wraps_nested_middlewares_in_order() {
        let order: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
        let o1 = order.clone();
        let o2 = order.clone();
        let h_order = order.clone();

        let root_scope = scope::<()>("rpc")
            .middleware(fn_layer(async move |req: NatsRequest, srv| {
                req.extensions_mut().insert(h_order.clone());
                o1.borrow_mut().push("outer_before");
                let res: NatsResponse = srv.call(req).await?;
                o1.borrow_mut().push("outer_after");
                Ok(res)
            }))
            .service(
                scope::<()>("users")
                    .middleware(fn_layer(async move |req: NatsRequest, srv| {
                        o2.borrow_mut().push("inner_before");
                        let res: NatsResponse = srv.call(req).await?;
                        o2.borrow_mut().push("inner_after");
                        Ok(res)
                    }))
                    .service(profile_handler),
            );

        let factories = root_scope.into_factories();
        assert_eq!(factories.len(), 1);
        assert_eq!(factories[0].subject(), "rpc.users.profile");

        let svc = Pipeline::new((), factories[0].create_service());
        let res = svc.call(mock_request(Bytes::new()).await).await.unwrap();

        assert_eq!(res.payload, Bytes::from_static(b"done"));
        assert_eq!(
            *order.borrow(),
            vec![
                "outer_before",
                "inner_before",
                "handler",
                "inner_after",
                "outer_after"
            ]
        );
    }
}
