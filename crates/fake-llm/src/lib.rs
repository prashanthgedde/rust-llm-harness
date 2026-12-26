//! In-process OpenAI-compatible chat-completions fake for offline tests.
//!
//! Bind `127.0.0.1:0`, script JSON / HTTP-error / SSE-chunk responses, and
//! record each request's Authorization header and JSON body.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

/// One inbound request captured by the fake server.
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub authorization: Option<String>,
    pub body: serde_json::Value,
}

/// A scripted reply served once, in FIFO order.
#[derive(Debug, Clone)]
pub enum ScriptedResponse {
    /// `200 OK` with a JSON body.
    Json(serde_json::Value),
    /// Non-2xx status with a raw body.
    HttpStatus { status: u16, body: String },
    /// SSE body written as successive raw TCP byte chunks.
    SseChunks(Vec<Vec<u8>>),
}

/// Background fake LLM HTTP server bound to an ephemeral localhost port.
pub struct FakeLlmServer {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl FakeLlmServer {
    /// Bind `127.0.0.1:0` and serve `responses` from a background task.
    pub async fn spawn(responses: Vec<ScriptedResponse>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind fake-llm listener");
        let addr = listener.local_addr().expect("local_addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let queue = Arc::new(Mutex::new(VecDeque::from(responses)));

        let requests_task = Arc::clone(&requests);
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let requests = Arc::clone(&requests_task);
                let queue = Arc::clone(&queue);
                tokio::spawn(async move {
                    if let Err(err) = handle_connection(stream, requests, queue).await {
                        eprintln!("[fake-llm] connection error: {err}");
                    }
                });
            }
        });

        Self { addr, requests }
    }

    /// Base URL suitable for `Config.base_url` (includes `/v1`).
    pub fn base_url(&self) -> String {
        format!("http://{}/v1", self.addr)
    }

    /// Snapshot of recorded requests in arrival order.
    pub async fn recorded(&self) -> Vec<RecordedRequest> {
        self.requests.lock().await.clone()
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    queue: Arc<Mutex<VecDeque<ScriptedResponse>>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = stream.set_nodelay(true);

    let (authorization, body) = read_http_request(&mut stream).await?;
    requests
        .lock()
        .await
        .push(RecordedRequest { authorization, body });

    let response = queue
        .lock()
        .await
        .pop_front()
        .ok_or("fake-llm: no scripted responses left")?;

    write_response(&mut stream, response).await?;
    Ok(())
}

async fn read_http_request(
    stream: &mut TcpStream,
) -> Result<(Option<String>, serde_json::Value), Box<dyn std::error::Error + Send + Sync>> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];

    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Err("fake-llm: connection closed before headers".into());
        }
        buf.extend_from_slice(&tmp[..n]);

        let Some(header_end) = find_bytes(&buf, b"\r\n\r\n") else {
            continue;
        };

        let headers = std::str::from_utf8(&buf[..header_end])?;
        let content_length = header_value(headers, "content-length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        let authorization = header_value(headers, "authorization").map(str::to_string);

        let mut body = buf[header_end + 4..].to_vec();
        while body.len() < content_length {
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
        }
        body.truncate(content_length);

        let json = if body.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&body)?
        };
        return Ok((authorization, json));
    }
}

async fn write_response(
    stream: &mut TcpStream,
    response: ScriptedResponse,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match response {
        ScriptedResponse::Json(value) => {
            let body = serde_json::to_vec(&value)?;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).await?;
            stream.write_all(&body).await?;
        }
        ScriptedResponse::HttpStatus { status, body } => {
            let reason = match status {
                400 => "Bad Request",
                401 => "Unauthorized",
                403 => "Forbidden",
                404 => "Not Found",
                429 => "Too Many Requests",
                500 => "Internal Server Error",
                502 => "Bad Gateway",
                503 => "Service Unavailable",
                _ => "Error",
            };
            let header = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).await?;
            stream.write_all(body.as_bytes()).await?;
        }
        ScriptedResponse::SseChunks(chunks) => {
            let total: usize = chunks.iter().map(Vec::len).sum();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(header.as_bytes()).await?;
            stream.flush().await?;
            for (i, chunk) in chunks.into_iter().enumerate() {
                if i > 0 {
                    // Give the client a chance to observe a split TCP read.
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                stream.write_all(&chunk).await?;
                stream.flush().await?;
            }
        }
    }
    stream.shutdown().await.ok();
    Ok(())
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn header_value<'a>(headers: &'a str, name: &str) -> Option<&'a str> {
    for line in headers.lines().skip(1) {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value.trim());
        }
    }
    None
}
