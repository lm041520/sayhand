//! Connect to the configured HTTPS proxy before starting TLS to the actual WSS host.
//! The CONNECT request contains no model credentials.
use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{
        self,
        handshake::client::{Request, Response},
    },
};

fn proxy(host: &str) -> Option<String> {
    if host != "api.openai.com" {
        return None;
    }
    let env = |key| std::env::var(key).ok().filter(|s| !s.trim().is_empty());
    if let Some(route) = env("SAYHAND_API_ROUTE") {
        return (route != "DIRECT").then_some(route);
    }
    if env("NO_PROXY")
        .or_else(|| env("no_proxy"))
        .is_some_and(|list| {
            list.split(',').any(|item| {
                let domain = item.trim().trim_start_matches('.').trim_end_matches(":443");
                domain == "*"
                    || host.eq_ignore_ascii_case(domain)
                    || host.ends_with(&format!(".{domain}"))
            })
        })
    {
        return None;
    }
    ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
        .into_iter()
        .find_map(env)
}

async fn tunnel(addr: &str, target: &str) -> Result<TcpStream> {
    let proxy = reqwest::Url::parse(addr).context("invalid proxy address")?;
    if proxy.scheme() != "http" || proxy.password().is_some() || !proxy.username().is_empty() {
        bail!("WebSocket requires an HTTP CONNECT proxy without credentials");
    }
    let mut stream = TcpStream::connect((
        proxy.host_str().context("proxy host")?,
        proxy.port_or_known_default().context("proxy port")?,
    ))
    .await?;
    stream.set_nodelay(true)?;
    stream
        .write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes())
        .await?;
    let mut header = Vec::new();
    while !header.ends_with(b"\r\n\r\n") {
        if header.len() >= 16384 {
            bail!("proxy header too large")
        }
        header.push(stream.read_u8().await?);
    }
    let status = std::str::from_utf8(&header)?
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .parse::<u16>()?;
    if status != 200 {
        bail!("proxy CONNECT status {status}")
    }
    Ok(stream)
}

pub async fn connect(
    req: Request,
) -> Result<(WebSocketStream<MaybeTlsStream<TcpStream>>, Response), tungstenite::Error> {
    let uri = req.uri();
    let host = uri.host().unwrap_or("");
    if uri.scheme_str() == Some("wss")
        && let Some(addr) = proxy(host)
    {
        let target = format!("{}:{}", host, uri.port_u16().unwrap_or(443));
        let stream = tunnel(&addr, &target)
            .await
            .map_err(|e| tungstenite::Error::Io(std::io::Error::other(e.to_string())))?;
        return tokio_tungstenite::client_async_tls(req, stream).await;
    }
    tokio_tungstenite::connect_async(req).await
}

#[tokio::test]
async fn connect_only_sends_destination() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut b = vec![];
        while !b.ends_with(b"\r\n\r\n") {
            b.push(sock.read_u8().await.unwrap())
        }
        assert_eq!(
            b,
            b"CONNECT api.openai.com:443 HTTP/1.1\r\nHost: api.openai.com:443\r\n\r\n"
        );
        sock.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
    });
    tunnel(&addr, "api.openai.com:443").await.unwrap();
    task.await.unwrap();
}
