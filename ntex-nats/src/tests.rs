#[cfg(test)]
pub(crate) mod test_utils {
    use crate::NatsRequest;

    use async_nats::Message;
    use bytes::Bytes;
    use ntex::util::Extensions;
    use std::cell::RefCell;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::rc::Rc;

    async fn mock_nats_client() -> async_nats::Client {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let info = b"INFO {\"server_id\":\"test\",\"version\":\"2.15.3\",\"proto\":1,\"go\":\"go1.27\",\"host\":\"127.0.0.1\",\"port\":4222,\"max_payload\":1048576}\r\n";
                let _ = socket.write_all(info);

                let mut buf = [0u8; 512];
                while let Ok(n) = socket.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if buf[..n].windows(4).any(|w| w == b"PING") {
                        let _ = socket.write_all(b"PONG\r\n");
                    }
                }
            }
        });

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .unwrap();

        let client = rt.block_on(async {
            async_nats::connect(format!("nats://{addr}"))
                .await
                .expect("mock NATS handshake should succeed")
        });

        std::thread::spawn(move || {
            rt.block_on(std::future::pending::<()>());
        });

        client
    }

    pub async fn mock_request(payload: impl Into<Bytes>) -> NatsRequest {
        let client = mock_nats_client().await;
        let payload = payload.into();
        let length = payload.len();

        let message = Message {
            subject: "test.subject".into(),
            reply: None,
            payload,
            headers: None,
            status: None,
            description: None,
            length,
        };

        NatsRequest {
            message,
            client,
            extensions: Rc::new(RefCell::new(Extensions::new())),
        }
    }
}
