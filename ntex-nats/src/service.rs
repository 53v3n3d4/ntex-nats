use crate::error::NatsResponseError;
use crate::request::{FromRequest, NatsRequest};
use crate::response::NatsResponse;

use ntex::service::boxed;
use ntex::service::{Ctx, Service};
use std::marker::PhantomData;

pub type BoxedNatsService<St = ()> = boxed::BoxService<St, NatsRequest, NatsResponse, ()>;

pub trait IntoNatsService<Args, St = ()>: Clone + 'static {
    fn into_service(self) -> BoxedNatsService<St>;
}

struct HandlerService<F, Args, St> {
    handler: F,
    _marker: PhantomData<fn(Args) -> St>,
}

// macro_rules! impl_into_nats_service {
//     ($($arg:ident),*) => {
//         impl<F, Fut, $($arg,)* Err, St> IntoNatsService<($($arg,)*), St> for F
//         where
//             F: Fn($($arg),*) -> Fut + Clone + 'static,
//             Fut: std::future::Future<Output = Result<NatsResponse, Err>> + 'static,
//             $($arg: FromRequest<St> + 'static,)*
//             Err: NatsResponseError<St> + 'static,
//             St: 'static,
//         {
//             fn into_service(self) -> BoxedNatsService<St> {
//                 boxed::service(HandlerService::<F, ($($arg,)*), St> {
//                     handler: self,
//                     _marker: PhantomData,
//                 })
//             }
//         }

//         impl<F, Fut, $($arg,)* Err, St> Service<St, NatsRequest> for HandlerService<F, ($($arg,)*), St>
//         where
//             F: Fn($($arg),*) -> Fut + Clone + 'static,
//             Fut: std::future::Future<Output = Result<NatsResponse, Err>>,
//             $($arg: FromRequest<St> + 'static,)*
//             Err: NatsResponseError<St> + 'static,
//             St: 'static,
//         {
//             type Res = NatsResponse;
//             type Error = ();

//             async fn call(
//                 &self,
//                 req: NatsRequest,
//                 ctx: Ctx<'_, Self, St>,
//             ) -> Result<Self::Res, Self::Error> {
//                 let st: &St = ctx.st();

//                 #[allow(non_snake_case, unused_labels)]
//                 let response = 'extract: {
//                     $(
//                         let $arg = match $arg::from_request(st, &req).await {
//                             Ok(val) => val,
//                             Err(err) => {
//                                 log::error!(
//                                     "Failed to extract handler argument: subject={}, extractor={}, err={:?}",
//                                     req.message.subject,
//                                     std::any::type_name::<$arg>(),
//                                     err,
//                                 );
//                                 // break 'extract NatsResponse::InternalServerError();
//                                 break 'extract err.error_response(st);
//                             }
//                         };
//                     )*

//                     match (self.handler)($($arg),*).await {
//                         Ok(res) => res,
//                         Err(err) => err.error_response(st),
//                     }
//                 };

//                 Ok(response)
//             }
//         }
//     };
// }
macro_rules! impl_into_nats_service {
    ($($arg:ident),*) => {
        impl<F, Fut, $($arg,)* Res, St> IntoNatsService<($($arg,)*), St> for F
        where
            F: Fn($($arg),*) -> Fut + Clone + 'static,
            Fut: std::future::Future<Output = Res> + 'static,
            $($arg: FromRequest<St> + 'static,)*
            Res: crate::response::Responder<St> + 'static,
            St: 'static,
        {
            fn into_service(self) -> BoxedNatsService<St> {
                boxed::service(HandlerService::<F, ($($arg,)*), St> {
                    handler: self,
                    _marker: PhantomData,
                })
            }
        }

        impl<F, Fut, $($arg,)* Res, St> Service<St, NatsRequest> for HandlerService<F, ($($arg,)*), St>
        where
            F: Fn($($arg),*) -> Fut + Clone + 'static,
            Fut: std::future::Future<Output = Res>,
            $($arg: FromRequest<St> + 'static,)*
            Res: crate::response::Responder<St> + 'static,
            St: 'static,
        {
            type Res = NatsResponse;
            type Error = ();

            async fn call(
                &self,
                req: NatsRequest,
                ctx: Ctx<'_, Self, St>,
            ) -> Result<Self::Res, Self::Error> {
                let st: &St = ctx.st();
                let _ = &req;
                let _ = st;

                #[allow(non_snake_case, unused_labels)]
                let response = 'extract: {
                    $(
                        let $arg = match $arg::from_request(st, &req).await {
                            Ok(val) => val,
                            Err(err) => {
                                log::error!(
                                    "Failed to extract handler argument: subject={}, extractor={}, err={:?}",
                                    req.message.subject,
                                    std::any::type_name::<$arg>(),
                                    err,
                                );
                                break 'extract err.error_response(st);
                            }
                        };
                    )*

                    (self.handler)($($arg),*).await.respond_to(st)
                };

                Ok(response)
            }
        }
    };
}

// This seems can be better like ntex/handler.rs
// Also seems ntex do something similar in ntex::web::extract
impl_into_nats_service!();
impl_into_nats_service!(A1);
impl_into_nats_service!(A1, A2);
impl_into_nats_service!(A1, A2, A3);
impl_into_nats_service!(A1, A2, A3, A4);
impl_into_nats_service!(A1, A2, A3, A4, A5);
impl_into_nats_service!(A1, A2, A3, A4, A5, A6);
impl_into_nats_service!(A1, A2, A3, A4, A5, A6, A7);
impl_into_nats_service!(A1, A2, A3, A4, A5, A6, A7, A8);
impl_into_nats_service!(A1, A2, A3, A4, A5, A6, A7, A8, A9);
impl_into_nats_service!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10);

pub struct HandlerEntry<H, Args> {
    pub subject: String,
    pub handler: H,
    pub _args: PhantomData<Args>,
}

impl<H, Args> HandlerEntry<H, Args> {
    pub fn new(subject: String, handler: H) -> Self {
        Self {
            subject,
            handler,
            _args: std::marker::PhantomData,
        }
    }
}

pub trait NatsServiceFactory<St = ()> {
    fn subject(&self) -> &str;
    fn create_service(&self) -> BoxedNatsService<St>;
}

impl<H, Args, St> NatsServiceFactory<St> for HandlerEntry<H, Args>
where
    H: IntoNatsService<Args, St>,
    St: 'static,
{
    fn subject(&self) -> &str {
        &self.subject
    }

    fn create_service(&self) -> BoxedNatsService<St> {
        self.handler.clone().into_service()
    }
}
