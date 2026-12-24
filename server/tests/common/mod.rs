#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use cointriumph::app::App;
use http_body_util::BodyExt;
use jiff::civil::{Date, date};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

pub struct Client {
    pub app: App,
    router: Router,
    pub token: String,
    /// The data folder of a server that has one, deleted with it.
    pub folder: Option<Arc<TempDir>>,
}

impl Client {
    /// A server without data on the 22nd of December 2026.
    pub fn stranger() -> Client {
        Client::of(App::in_memory(|| date(2026, 12, 22)).unwrap(), None)
    }

    /// A server whose requests to the outside all end up at the fake.
    pub fn with(fake: &Fake) -> Client {
        Client::at(&fake.url)
    }

    /// The same on a day the test decides.
    pub fn on(fake: &Fake, today: fn() -> Date) -> Client {
        Client::reaching(&fake.url, today)
    }

    pub fn at(url: &str) -> Client {
        Client::reaching(url, || date(2026, 12, 22))
    }

    fn reaching(url: &str, today: fn() -> Date) -> Client {
        Client::of(App::in_memory(today).unwrap().instead(url), None)
    }

    /// A server without data that keeps its files in a folder.
    pub fn on_disk() -> Client {
        Client::in_folder(Arc::new(TempDir::new().unwrap()))
    }

    pub fn in_folder(folder: Arc<TempDir>) -> Client {
        Client::of(App::open(folder.path(), || date(2026, 12, 22)).unwrap(), Some(folder))
    }

    /// A server that answers to these names without a password.
    pub fn named(hosts: &str) -> Client {
        Client::of(App::in_memory(|| date(2026, 12, 22)).unwrap().answering_to(hosts), None)
    }

    fn of(app: App, folder: Option<Arc<TempDir>>) -> Client {
        Client { router: app.clone().router(), app, token: String::new(), folder }
    }

    /// A server with a first set of categories and a giro account of 1,000 euros.
    pub async fn new() -> Client {
        Client::stranger().begun().await
    }

    pub async fn begun(self) -> Client {
        self.act(json!({ "do": "start", "categories": categories() })).await;
        self.act(json!({ "do": "addAccount", "name": "Giro", "balance": 100000 })).await;
        self
    }

    /// Another device on the same server.
    pub fn device(&self, token: &str) -> Client {
        Client { app: self.app.clone(), router: self.router.clone(), token: token.to_owned(), folder: self.folder.clone() }
    }

    pub async fn raw(&self, method: &str, path: &str, body: Vec<u8>) -> (StatusCode, Vec<u8>) {
        let (status, _, bytes) = self.full(method, path, "application/json", body).await;
        (status, bytes)
    }

    pub async fn full(&self, method: &str, path: &str, kind: &str, body: Vec<u8>) -> (StatusCode, HeaderMap, Vec<u8>) {
        self.asking(method, path, &[("content-type", kind)], body).await
    }

    /// A request with headers of its own.
    pub async fn asking(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(format!("/api{path}"));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if !self.token.is_empty() {
            request = request.header("authorization", format!("Bearer {}", self.token));
        }
        let response = self.router.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
        let (head, body) = response.into_parts();
        (head.status, head.headers, body.collect().await.unwrap().to_bytes().to_vec())
    }

    /// Sends text fields and then a file, as a form on a page does.
    pub async fn upload(&self, path: &str, fields: &[(&str, &str)], file: &[u8]) -> (StatusCode, Value) {
        let mut body = vec![];
        for (name, text) in fields {
            body.extend_from_slice(format!("--cut\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{text}\r\n").as_bytes());
        }
        body.extend_from_slice(b"--cut\r\ncontent-disposition: form-data; name=\"file\"; filename=\"x\"\r\n\r\n");
        body.extend_from_slice(file);
        body.extend_from_slice(b"\r\n--cut--\r\n");
        let (status, _, bytes) = self.full("POST", path, "multipart/form-data; boundary=cut", body).await;
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub async fn send(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, bytes) = self.raw(method, path, body.to_string().into_bytes()).await;
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, answer) = self.send(method, path, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
        answer
    }

    /// Runs a command and returns its result.
    pub async fn act(&self, command: Value) -> Value {
        self.ok("POST", "/do", json!({ "since": 0, "command": command })).await["result"].clone()
    }

    /// The code a command is turned down with.
    pub async fn refused(&self, command: Value) -> String {
        let (status, answer) = self.send("POST", "/do", json!({ "since": 0, "command": command })).await;
        assert!(status.is_client_error(), "{status} {answer}");
        answer["error"].as_str().unwrap().to_owned()
    }

    pub async fn state(&self) -> Value {
        self.ok("GET", "/state", Value::Null).await
    }

    /// Reads lines of `day;name;amount` into the account of that name.
    pub async fn import(&self, account: &str, lines: &[&str]) -> Value {
        let id = self.account(account).await["id"].as_str().unwrap().to_owned();
        let text = format!("Datum;Name;Betrag\n{}\n", lines.join("\n"));
        self.file(&format!("account={id}"), text.as_bytes()).await
    }

    pub async fn file(&self, query: &str, bytes: &[u8]) -> Value {
        let (status, answer) = self.raw("POST", &format!("/import?{query}"), bytes.to_vec()).await;
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&answer));
        serde_json::from_slice(&answer).unwrap()
    }

    pub async fn account(&self, name: &str) -> Value {
        named(&self.state().await["accounts"], name)
    }

    /// The newest booking of this name.
    pub async fn booking(&self, name: &str) -> Value {
        named(&self.state().await["bookings"], name)
    }

    pub async fn bookings(&self) -> Vec<Value> {
        self.state().await["bookings"].as_array().unwrap().clone()
    }
}

pub fn named(list: &Value, name: &str) -> Value {
    list.as_array().unwrap().iter().find(|x| x["name"] == name).unwrap_or_else(|| panic!("no {name} in {list}")).clone()
}

/// The signature many services want, in base64.
pub fn hmac(key: &str, text: &str) -> String {
    use base64::Engine;
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, key.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(aws_lc_rs::hmac::sign(&key, text.as_bytes()))
}

pub fn categories() -> Value {
    json!([
        { "name": "Wohnen", "art": "wohnen", "hue": 6, "subs": [{ "name": "Miete" }, { "name": "Internet" }] },
        { "name": "Lebensmittel", "art": "lebensmittel", "hue": 3, "limit": 40000, "subs": [{ "name": "Supermarkt" }, { "name": "Bäcker" }] },
        { "name": "Freizeit", "art": "freizeit", "hue": 2, "subs": [{ "name": "Kino" }] },
        { "name": "Einkommen", "art": "einkommen", "hue": 3, "kind": "in", "subs": [{ "name": "Gehalt" }] },
        { "name": "Ersparnisse", "art": "sparen", "hue": 7, "kind": "save", "subs": [] },
        { "name": "Umbuchung", "art": "tausch", "hue": 5, "kind": "move", "subs": [] },
    ])
}

/// Stands in for every service outside. It gives the answers it was told, by
/// method and path, and remembers what it was asked. A path that ends in `*`
/// fits everything that begins like it, and `GET /list?page=2` goes before
/// `GET /list` when the query contains `page=2`.
pub struct Fake {
    pub url: String,
    told: Arc<Told>,
}

/// A status and a body.
type Reply = (u16, Vec<u8>);

#[derive(Default)]
struct Told {
    answers: Mutex<HashMap<String, Vec<Reply>>>,
    asked: Mutex<Vec<Asked>>,
}

impl Told {
    fn answer(&self, what: &str, query: &str) -> Option<Reply> {
        let mut answers = self.answers.lock().unwrap();
        let by_query = |told: &&String| told.split_once('?').is_some_and(|(path, part)| path == what && query.contains(part));
        let by_start = |told: &&String| told.strip_suffix('*').is_some_and(|start| what.starts_with(start));
        let longest = answers.keys().filter(by_query).max_by_key(|told| told.len());
        let told = longest.or_else(|| answers.keys().find(|told| *told == what)).or_else(|| answers.keys().find(by_start))?.clone();
        let list = answers.get_mut(&told)?;
        Some(if list.len() > 1 { list.remove(0) } else { list[0].clone() })
    }
}

#[derive(Clone, Debug)]
pub struct Asked {
    /// Such as `GET /accounts`.
    pub what: String,
    pub query: String,
    pub authorization: String,
    pub headers: HeaderMap,
    pub body: String,
    pub bytes: Vec<u8>,
}

impl Fake {
    pub async fn start() -> Fake {
        let told = Arc::new(Told::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().fallback(play).with_state(told.clone());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Fake { url, told }
    }

    /// A JSON answer. A plain string goes out as text.
    pub fn answer(&self, what: &str, body: Value) {
        let text = body.as_str().map_or_else(|| body.to_string(), str::to_owned);
        self.answer_text(what, &text);
    }

    pub fn answer_text(&self, what: &str, body: &str) {
        self.answer_bytes(what, body.as_bytes());
    }

    /// A path may end in `*` and then answers for all that begin like it.
    pub fn answer_bytes(&self, what: &str, body: &[u8]) {
        self.told.answers.lock().unwrap().insert(what.to_owned(), vec![(200, body.to_owned())]);
    }

    pub fn refuse(&self, what: &str, status: u16) {
        self.refuse_with(what, status, "");
    }

    pub fn refuse_with(&self, what: &str, status: u16, body: &str) {
        self.told.answers.lock().unwrap().insert(what.to_owned(), vec![(status, body.as_bytes().to_vec())]);
    }

    /// Several answers one after the other, of which the last one stays.
    pub fn answers(&self, what: &str, list: &[(u16, Value)]) {
        let list = list.iter().map(|(status, body)| (*status, body.to_string().into_bytes())).collect();
        self.told.answers.lock().unwrap().insert(what.to_owned(), list);
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.told.asked.lock().unwrap().clone()
    }

    pub fn last(&self, what: &str) -> Asked {
        self.asked().into_iter().rfind(|a| a.what == what).unwrap_or_else(|| panic!("nobody asked for {what}"))
    }
}

async fn play(State(told): State<Arc<Told>>, request: Request<Body>) -> Response {
    let (head, body) = request.into_parts();
    let what = format!("{} {}", head.method, head.uri.path());
    let bytes = body.collect().await.unwrap().to_bytes().to_vec();
    let body = String::from_utf8_lossy(&bytes).into_owned();
    let authorization = head.headers.get(header::AUTHORIZATION).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
    let query = head.uri.query().unwrap_or_default().to_owned();
    let answer = told.answer(&what, &query);
    told.asked.lock().unwrap().push(Asked { what: what.clone(), query, authorization, headers: head.headers, body, bytes });
    let (status, text) = answer.unwrap_or_else(|| (404, format!("nobody told the fake about {what}").into_bytes()));
    (StatusCode::from_u16(status).unwrap(), [(header::CONTENT_TYPE, "application/json")], text).into_response()
}
