use crate::app::App;
use crate::request::NatsRequest;
use crate::response::NatsResponse;

use futures_util::StreamExt;
use ntex::service::Pipeline;
use ntex::util::Extensions;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

type NatsPipeline = Rc<Pipeline<NatsRequest, NatsResponse, ()>>;

/// NATS server runner that binds an [`App`](crate::app::App) to a NATS connection.
///
/// ```rust,no_run
/// use ntex::http::StatusCode;
/// use ntex_nats::app::App;
/// use ntex_nats::error::NatsResponseError;
/// use ntex_nats::request::NatsRequest;
/// use ntex_nats::response::NatsResponse;
/// use ntex_nats::server::Server;
/// use ntex_nats_macros::subject;
/// use tokio_util::sync::CancellationToken;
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
/// #[subject("echo")]
/// async fn echo(req: NatsRequest) -> Result<NatsResponse, MyError> {
///     Ok(NatsResponse::Ok().body(req.message.payload))
/// }
///
/// #[ntex::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let client = async_nats::connect("nats://127.0.0.1:4222").await?;
///     let token = CancellationToken::new();
///
///     Server::new(client, "my-workers", 2)
///         .run(token, || (), || App::new().service(echo))
///         .await?;
///
///     Ok(())
/// }
/// ```
pub struct Server {
    client: async_nats::Client,
    queue_group: String,
    workers: usize,
}

impl Server {
    pub fn new(client: async_nats::Client, queue_group: &str, workers: usize) -> Self {
        Self {
            client,
            queue_group: queue_group.to_string(),
            workers,
        }
    }

    pub async fn run<St, F>(
        self,
        shutdown_token: CancellationToken,
        state: St,
        app_factory: F,
    ) -> std::io::Result<()>
    where
        St: Clone + Send + Sync + 'static,
        F: Fn() -> App<St> + Send + Sync + 'static,
    {
        let mut handles = Vec::with_capacity(self.workers);
        let app_factory = Arc::new(app_factory);

        for worker_idx in 0..self.workers {
            let app_factory = Arc::clone(&app_factory);
            let nats_client = self.client.clone();
            let queue = self.queue_group.clone();
            let token = shutdown_token.clone();
            let st = state.clone();

            let handle = std::thread::Builder::new()
                .name(format!("ntex-nats-worker-{worker_idx}"))
                .spawn(move || -> std::io::Result<()> {
                    ntex::rt::System::build()
                        .name(format!("nats-worker-{worker_idx}"))
                        .build(ntex::rt::DefaultRuntime)
                        .block_on(async move {
                            let app = app_factory();

                            // Wrap service with middleware
                            let wrapped_services: Vec<(String, NatsPipeline)> = app
                                .services
                                .iter()
                                .map(|factory| {
                                    let svc = factory.create_service();
                                    let wrapped = app.wrap_service(svc);
                                    (
                                        factory.subject().to_string(),
                                        Rc::new(Pipeline::new(st.clone(), wrapped)),
                                    )
                                })
                                .collect();

                            let mut sub_handles = Vec::with_capacity(wrapped_services.len());

                            for (subject, service) in wrapped_services {
                                let mut subscriber = nats_client
                                    .queue_subscribe(subject, queue.clone())
                                    .await
                                    .map_err(std::io::Error::other)?;

                                let client = nats_client.clone();
                                let sub_token = token.clone();

                                let sub_handle = ntex::rt::spawn(async move {
                                    loop {
                                        tokio::select! {
                                            _ = sub_token.cancelled() => {
                                                // Explicitly unsubscribe while the rt is still running
                                                let _ = subscriber.unsubscribe().await;
                                                break;
                                            }
                                            maybe_msg = subscriber.next() => {
                                                let Some(msg) = maybe_msg else {
                                                    break;
                                                };

                                                let req = NatsRequest {
                                                    message: msg,
                                                    client: client.clone(),
                                                    extensions: Rc::new(RefCell::new(Extensions::new())),
                                                };
                                                let svc = service.clone();

                                                ntex::rt::spawn(async move {
                                                    let start = Instant::now();
                                                    let req_bytes = req.message.payload.len();
                                                    let subject = req.message.subject.clone();

                                                    if let Ok(response) = svc.call(req.clone()).await {
                                                        let res_bytes = response.payload.len();
                                                        let status = response.status;

                                                        if let Some(reply) = &req.message.reply {
                                                            let publish_res = match response.headers {
                                                                Some(headers) => {
                                                                    req.client
                                                                        .publish_with_headers(reply.clone(), headers, response.payload)
                                                                        .await
                                                                }
                                                                None => req.client.publish(reply.clone(), response.payload).await,
                                                            };
                                                            if let Err(e) = publish_res {
                                                                log::error!(
                                                                    "Failed to publish NATS RPC reply: subject={} err={:?}",
                                                                    subject,
                                                                    e
                                                                );
                                                            }
                                                        }

                                                        log::info!(
                                                            "RPC request subject={} {} req {} res {} {:.6}",
                                                            subject,
                                                            status.as_u16(),
                                                            req_bytes,
                                                            res_bytes,
                                                            start.elapsed().as_secs_f64(),
                                                        );
                                                    }
                                                });
                                            }
                                        }
                                    }
                                });

                                sub_handles.push(sub_handle);
                            }

                            token.cancelled().await;

                            for sub_handle in sub_handles {
                                let _ = sub_handle.await;
                            }

                            Ok(())
                        })
                })?;

            handles.push(handle);
        }

        // Wait for worker threads
        ntex::rt::spawn_blocking(move || {
            for handle in handles {
                handle
                    .join()
                    .map_err(|_| std::io::Error::other("Worker thread panicked"))??;
            }
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(std::io::Error::other)?
    }
}
