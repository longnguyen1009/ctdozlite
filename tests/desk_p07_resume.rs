//! Local synthetic HTTP fixture. No provider access or session files.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use zalo_rust::citilap_bridge::{fetch_bridge_media_bytes, BridgeConfig};

#[tokio::test]
async fn partial_bridge_get_reauthorizes_and_requires_same_representation() {
    for (status, tag, range, allowed) in [
        ("206 Partial Content", "v1", "3-5/6", true),
        ("206 Partial Content", "v2", "3-5/6", false),
        ("206 Partial Content", "v1", "2-4/6", false),
        ("403 Forbidden", "v1", "3-5/6", false),
        ("200 OK", "v1", "3-5/6", false),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let cfg = BridgeConfig {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            api_token: "offline".into(),
        };
        let server = std::thread::spawn(move || {
            for part in 0..2 {
                let start = Instant::now();
                let mut socket = loop {
                    if let Ok((s, _)) = listener.accept() {
                        break s;
                    }
                    assert!(start.elapsed() < Duration::from_secs(5));
                    std::thread::sleep(Duration::from_millis(5));
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let headers = BufReader::new(&socket)
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                assert!(headers.contains("authorization: bearer offline"));
                if part == 0 {
                    write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: 6\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nabc").unwrap();
                    std::thread::sleep(Duration::from_millis(30));
                } else {
                    assert!(headers.contains("range: bytes=3-"));
                    assert!(headers.contains("if-range: \"v1\""));
                    write!(socket, "HTTP/1.1 {status}\r\nContent-Length: 3\r\nContent-Range: bytes {range}\r\nETag: \"{tag}\"\r\nConnection: close\r\n\r\ndef").unwrap();
                }
            }
        });
        let result = fetch_bridge_media_bytes(&cfg, "/api/desk/v1/media/med_test/bytes", 6).await;
        server.join().unwrap();
        if allowed {
            assert_eq!(result.unwrap(), b"abcdef");
        } else {
            assert!(result.is_err());
        }
    }
}
