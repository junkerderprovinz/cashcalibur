mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::routing::{get, post};
use cashcalibur::serving::{Limits, serve};
use common::Client;
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};
use tower_http::compression::CompressionLayer;

const STALL: Duration = Duration::from_millis(500);

fn quick() -> Limits {
    Limits { head: STALL, stall: STALL, least: 100, ..Limits::default() }
}

struct Server(std::net::SocketAddr);

impl Server {
    async fn start(router: Router, limits: Limits) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(serve(listener, router, limits));
        Server(address)
    }

    async fn sends(&self, text: &str) -> TcpStream {
        let mut line = TcpStream::connect(self.0).await.unwrap();
        line.write_all(text.as_bytes()).await.unwrap();
        line
    }
}

/// What comes until the server hangs up, or None if it does not.
async fn rest(line: &mut TcpStream) -> Option<String> {
    let mut said = vec![];
    // A connection with bytes nobody has read ends in an error.
    let _ = timeout(8 * STALL, line.read_to_end(&mut said)).await.ok()?;
    Some(String::from_utf8_lossy(&said).into_owned())
}

/// What has come after a while on a connection that stays.
async fn start_of(line: &mut TcpStream) -> String {
    let mut said = vec![0; 1000];
    let count = timeout(8 * STALL, line.read(&mut said)).await.expect("no answer").unwrap();
    String::from_utf8_lossy(&said[..count]).into_owned()
}

fn echo() -> Router {
    Router::new().route("/", get(|| async { "here" }).post(|body: Bytes| async move { body.len().to_string() }))
}

#[tokio::test]
async fn a_head_that_never_ends_is_cut_off() {
    let server = Server::start(echo(), quick()).await;
    let mut line = server.sends("GET / HTTP/1.1\r\nHost: a\r\nX-Slow: ").await;
    assert!(rest(&mut line).await.is_some());
}

#[tokio::test]
async fn a_head_is_held_up_to_32_kb() {
    let server = Server::start(echo(), Limits::default()).await;
    let cookies = |kb: usize| format!("GET / HTTP/1.1\r\nHost: a\r\nCookie: {}", "a".repeat(kb << 10));
    let mut line = server.sends(&format!("{}\r\n\r\n", cookies(24))).await;
    assert!(start_of(&mut line).await.starts_with("HTTP/1.1 200"));
    let mut line = server.sends(&cookies(40)).await;
    assert!(start_of(&mut line).await.starts_with("HTTP/1.1 431"));
}

#[tokio::test]
async fn a_body_that_stops_coming_ends_the_request() {
    let server = Server::start(echo(), quick()).await;
    let mut line = server.sends("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1000\r\n\r\nabc").await;
    assert!(rest(&mut line).await.is_some());
}

#[tokio::test]
async fn a_slow_body_arrives_however_long_it_takes() {
    let server = Server::start(echo(), quick()).await;
    let mut line = server.sends("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1000\r\n\r\n").await;
    for _ in 0..10 {
        sleep(STALL / 4).await;
        line.write_all(&[b'a'; 100]).await.unwrap();
    }
    assert!(start_of(&mut line).await.ends_with("1000"));
}

#[tokio::test]
async fn a_body_that_only_trickles_ends_the_request() {
    let server = Server::start(echo(), quick()).await;
    let mut line = server.sends("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1000\r\n\r\n").await;
    let mut taken = 0;
    while taken < 30 && line.write_all(b"a").await.is_ok() {
        sleep(STALL / 5).await;
        taken += 1;
    }
    assert!(taken < 30);
}

#[tokio::test]
async fn a_body_in_single_bytes_is_handed_on_in_larger_parts() {
    let parts = Arc::new(AtomicUsize::new(0));
    let count = |State(parts): State<Arc<AtomicUsize>>, mut body: Body| async move {
        let mut whole = 0;
        while let Some(frame) = body.frame().await {
            whole += frame.unwrap().into_data().unwrap().len();
            parts.fetch_add(1, Ordering::Relaxed);
        }
        whole.to_string()
    };
    let router = Router::new().route("/", post(count)).with_state(parts.clone());
    let server = Server::start(router, Limits::default()).await;
    let body = "1\r\na\r\n".repeat(5000);
    let mut line = server.sends(&format!("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n{body}0\r\n\r\n")).await;
    assert!(start_of(&mut line).await.ends_with("5000"));
    assert_eq!(parts.load(Ordering::Relaxed), 1);
}

struct Gone(Arc<AtomicBool>);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Answers without an end, and whether the last of them is gone.
fn endless() -> (Router, Arc<AtomicBool>) {
    let gone = Arc::new(AtomicBool::new(false));
    let flag = gone.clone();
    let answer = move || async move {
        let held = Gone(flag);
        Body::from_stream(stream::repeat_with(move || {
            let _held = &held;
            Ok::<_, std::io::Error>(Bytes::from_static(&[b'a'; 16 << 10]))
        }))
    };
    (Router::new().route("/", get(answer)), gone)
}

#[tokio::test]
async fn an_answer_nobody_reads_is_let_go() {
    let (router, gone) = endless();
    let server = Server::start(router, quick()).await;
    let _line = server.sends("GET / HTTP/1.1\r\nHost: a\r\n\r\n").await;
    sleep(6 * STALL).await;
    assert!(gone.load(Ordering::Relaxed));
}

#[tokio::test]
async fn an_answer_somebody_reads_slowly_goes_on() {
    let (router, gone) = endless();
    let server = Server::start(router, quick()).await;
    let mut line = server.sends("GET / HTTP/1.1\r\nHost: a\r\n\r\n").await;
    let mut part = vec![0; 4 << 20];
    for _ in 0..24 {
        line.read_exact(&mut part).await.unwrap();
        sleep(STALL / 8).await;
    }
    assert!(!gone.load(Ordering::Relaxed));
}

#[tokio::test]
async fn news_may_be_long_in_coming() {
    let late = stream::once(async {
        sleep(4 * STALL).await;
        Ok::<_, std::io::Error>("late")
    });
    let news = stream::once(async { Ok("soon ") }).chain(late);
    let body = Arc::new(std::sync::Mutex::new(Some(Body::from_stream(news))));
    let router = Router::new().route("/", get(move || async move { body.lock().unwrap().take().unwrap() }));
    let server = Server::start(router, quick()).await;
    let mut line = server.sends("GET / HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await;
    let said = rest(&mut line).await.unwrap();
    assert!(said.contains("soon") && said.contains("late"), "{said}");
}

#[tokio::test]
async fn strangers_push_out_the_oldest_of_them() {
    let server = Server::start(echo(), Limits { strangers: 3, ..Limits::default() }).await;
    let mut lines = vec![];
    for _ in 0..3 {
        lines.push(server.sends("GET / HTTP/1.1\r\n").await);
        sleep(Duration::from_millis(20)).await;
    }
    let mut last = server.sends("GET / HTTP/1.1\r\nHost: a\r\n\r\n").await;
    assert!(start_of(&mut last).await.ends_with("here"));
    assert!(rest(&mut lines[0]).await.is_some());
    lines[1].write_all(b"Host: a\r\n\r\n").await.unwrap();
    assert!(start_of(&mut lines[1]).await.ends_with("here"));
}

#[tokio::test]
async fn strangers_do_not_push_out_who_is_signed_in() {
    let owner = Client::new().await.locked("ein langes Wort").await;
    let server = Server::start(owner.app.clone().router(), Limits { strangers: 3, ..Limits::default() }).await;
    let cookie = format!("cashcalibur={}", owner.cookie("cashcalibur").unwrap());
    let mut news = server.sends(&format!("GET /api/events HTTP/1.1\r\nHost: a\r\nCookie: {cookie}\r\n\r\n")).await;
    assert!(start_of(&mut news).await.starts_with("HTTP/1.1 200"));
    let mut crowd = vec![];
    for _ in 0..8 {
        crowd.push(server.sends("GET / HTTP/1.1\r\n").await);
        sleep(Duration::from_millis(20)).await;
    }
    owner.act(json!({ "do": "addAccount", "name": "Bar", "balance": 0 })).await;
    assert!(start_of(&mut news).await.contains("data:"));
}

#[tokio::test]
async fn only_so_many_answers_are_compressed_at_once() {
    let (router, _) = endless();
    let server = Server::start(router.layer(CompressionLayer::new()), Limits { packed: 1, ..Limits::default() }).await;
    let ask = "GET / HTTP/1.1\r\nHost: a\r\nAccept-Encoding: gzip\r\n\r\n";
    let (mut first, mut second) = (server.sends(ask).await, server.sends(ask).await);
    let packed = |head: &str| head.to_lowercase().contains("content-encoding: gzip");
    let heads = [start_of(&mut first).await, start_of(&mut second).await];
    assert_eq!(heads.iter().filter(|h| packed(h)).count(), 1, "{heads:?}");
    drop((first, second));
    sleep(STALL).await;
    let mut third = server.sends(ask).await;
    assert!(packed(&start_of(&mut third).await));
}
