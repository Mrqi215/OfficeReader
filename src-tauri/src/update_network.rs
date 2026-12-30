use reqwest::{Client, ClientBuilder, Proxy, Url};
use std::time::Duration;

pub(super) fn client(proxy_url: Option<&str>) -> Result<Client, String> {
    client_builder(proxy_url)?
        .build()
        .map_err(|error| format!("无法初始化更新连接：{error}"))
}

fn client_builder(proxy_url: Option<&str>) -> Result<ClientBuilder, String> {
    // Keep system-proxy enabled in Cargo.toml: disabling reqwest's default
    // features otherwise removes Windows Internet Settings proxy discovery.
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .https_only(true);
    if let Some(value) = proxy_url.map(str::trim).filter(|value| !value.is_empty()) {
        let invalid = || {
            "代理地址无效，请填写 HTTP、HTTPS、SOCKS5 或 SOCKS5H 地址和端口，不含账号、密码或路径。"
                .to_string()
        };
        let url = Url::parse(value).map_err(|_| invalid())?;
        if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h")
            || url.host_str().is_none()
            || url.port_or_known_default().is_none_or(|port| port == 0)
            || !matches!(url.path(), "" | "/")
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(invalid());
        }
        // An explicit proxy overrides auto discovery for both GitHub and its
        // redirected release-asset hosts. Never fall back to a direct request.
        builder = builder.proxy(Proxy::all(url).map_err(|_| invalid())?);
    }
    Ok(builder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::Command;
    use std::time::Instant;

    fn accept(listener: &TcpListener) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    return stream;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "request did not reach the proxy");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("proxy accept failed: {error}"),
            }
        }
    }

    fn request(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            bytes.push(byte[0]);
            assert!(bytes.len() < 16384);
        }
        String::from_utf8(bytes).unwrap()
    }

    fn redirect_proxy() -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut stream = accept(&listener);
            assert!(request(&mut stream).starts_with("GET http://github.invalid/update.exe "));
            stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://assets.invalid/update.exe\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            drop(stream);
            let mut stream = accept(&listener);
            assert!(request(&mut stream).starts_with("GET http://assets.invalid/update.exe "));
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nMZproxy",
                )
                .unwrap();
        });
        (proxy, server)
    }

    fn fetch_redirect(proxy: Option<&str>) {
        tauri::async_runtime::block_on(async {
            // Only local test fixtures use HTTP; production stays HTTPS-only.
            let response = client_builder(proxy)
                .unwrap()
                .https_only(false)
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap()
                .get("http://github.invalid/update.exe")
                .send()
                .await
                .unwrap();
            assert_eq!(response.bytes().await.unwrap().as_ref(), b"MZproxy");
        });
    }

    #[test]
    fn explicit_proxy_routes_cross_host_redirects() {
        let (proxy, server) = redirect_proxy();
        fetch_redirect(Some(&proxy));
        server.join().unwrap();
    }

    #[test]
    fn environment_proxy_routes_cross_host_redirects() {
        let (proxy, server) = redirect_proxy();
        // Environment changes are isolated from concurrently running tests.
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.args([
            "--exact",
            "update_network::tests::environment_proxy_child",
            "--nocapture",
        ]);
        for key in [
            "HTTP_PROXY",
            "http_proxy",
            "HTTPS_PROXY",
            "https_proxy",
            "ALL_PROXY",
            "all_proxy",
            "NO_PROXY",
            "no_proxy",
            "REQUEST_METHOD",
        ] {
            child.env_remove(key);
        }
        let output = child
            .env("HTTP_PROXY", proxy)
            .env("OFFICE_READER_PROXY_TEST_CHILD", "1")
            .output()
            .unwrap();
        server.join().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    #[test]
    fn environment_proxy_child() {
        if std::env::var_os("OFFICE_READER_PROXY_TEST_CHILD").is_some() {
            fetch_redirect(None);
        }
    }

    #[test]
    fn https_manifest_and_asset_requests_use_proxy_tunnels() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for host in ["github.invalid", "assets.invalid"] {
                let mut stream = accept(&listener);
                assert!(request(&mut stream).starts_with(&format!("CONNECT {host}:443 ")));
                stream.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
        });
        tauri::async_runtime::block_on(async {
            let client = client(Some(&proxy)).unwrap();
            for url in [
                "https://github.invalid/latest.json",
                "https://assets.invalid/update.exe",
            ] {
                assert!(client.get(url).send().await.is_err());
            }
            assert!(client
                .get("http://github.invalid/update.exe")
                .send()
                .await
                .is_err());
        });
        server.join().unwrap();
    }

    #[test]
    fn socks5h_sends_hostname_to_proxy_without_local_dns() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = format!("socks5h://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut stream = accept(&listener);
            let mut hello = [0; 3];
            stream.read_exact(&mut hello).unwrap();
            assert_eq!(hello, [5, 1, 0]);
            stream.write_all(&[5, 0]).unwrap();
            let mut header = [0; 5];
            stream.read_exact(&mut header).unwrap();
            assert_eq!(&header[..4], &[5, 1, 0, 3]);
            let mut host = vec![0; header[4] as usize];
            stream.read_exact(&mut host).unwrap();
            assert_eq!(host, b"assets.invalid");
            let mut port = [0; 2];
            stream.read_exact(&mut port).unwrap();
            assert_eq!(u16::from_be_bytes(port), 80);
            stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).unwrap();
            assert!(request(&mut stream).starts_with("GET /update.exe "));
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nMZproxy",
                )
                .unwrap();
        });
        tauri::async_runtime::block_on(async {
            let response = client_builder(Some(&proxy))
                .unwrap()
                .https_only(false)
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap()
                .get("http://assets.invalid/update.exe")
                .send()
                .await
                .unwrap();
            assert_eq!(response.bytes().await.unwrap().as_ref(), b"MZproxy");
        });
        server.join().unwrap();
    }

    #[test]
    fn proxy_addresses_are_validated_without_exposing_credentials() {
        for proxy in [
            None,
            Some("  "),
            Some("http://127.0.0.1:7890"),
            Some("https://localhost:7890"),
            Some("socks5://[::1]:1080"),
            Some(" socks5h://localhost:1080 "),
        ] {
            assert!(client_builder(proxy).is_ok(), "{proxy:?}");
        }
        for proxy in [
            "127.0.0.1:7890",
            "ftp://localhost:7890",
            "socks5://localhost",
            "http://localhost:0",
            "http://localhost:7890/path",
            "http://localhost:7890/?token=secret",
            "http://user:secret@localhost:7890",
            "http://localhost:7890/#secret",
        ] {
            let error = client_builder(Some(proxy)).err().unwrap();
            assert!(error.contains("代理地址无效"));
            assert!(!error.contains("secret"));
        }
    }
}
