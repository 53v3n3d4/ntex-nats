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
