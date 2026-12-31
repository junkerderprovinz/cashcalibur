#![allow(dead_code)]

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use cashcalibur::app::App;
use http_body_util::BodyExt;
use jiff::civil::{Date, date};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;
use tracing::subscriber::DefaultGuard;

/// One browser on a server, in German where a request says nothing else. It keeps
/// cookies as browsers do.
pub struct Client {
    pub app: App,
    router: Router,
    cookies: Mutex<Vec<Cookie>>,
    /// Where its requests come from.
    pub address: Option<IpAddr>,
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

    /// A server that believes these proxies.
    pub fn behind(proxies: &str) -> Client {
        Client::of(App::in_memory(|| date(2026, 12, 22)).unwrap().behind(proxies).unwrap(), None)
    }

    pub fn of(app: App, folder: Option<Arc<TempDir>>) -> Client {
        Client { router: app.clone().router(), app, cookies: Mutex::default(), address: None, folder }
    }

    /// A browser that asks `router`, behind which an app comes and goes. `app` has
    /// nothing to do with it.
    pub fn through(router: Router, folder: Arc<TempDir>) -> Client {
        Client { router, ..Client::of(App::in_memory(|| date(2026, 12, 22)).unwrap(), Some(folder)) }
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

    /// Another device on the same server that nobody has signed in on.
    pub fn guest(&self) -> Client {
        Client { app: self.app.clone(), router: self.router.clone(), cookies: Mutex::default(), address: self.address, folder: self.folder.clone() }
    }

    /// A second browser with the same cookies, as after a theft.
    pub fn copy(&self) -> Client {
        Client { cookies: Mutex::new(self.cookies.lock().unwrap().clone()), ..self.guest() }
    }

    /// The same browser at another address.
    pub fn from(self, address: &str) -> Client {
        Client { address: Some(address.parse().unwrap()), ..self }
    }

    /// Sets the first password from a new device, which is signed in after it.
    pub async fn locked(&self, password: &str) -> Client {
        let device = self.guest();
        device.signin("PUT", "me/password", json!({ "next": password })).await;
        device
    }

    pub async fn change_password(&self, current: &str, next: &str) {
        self.signin("PUT", "me/password", json!({ "current": current, "next": next })).await;
    }

    pub async fn remove_password(&self, current: &str) {
        self.signin("DELETE", "me/password", json!({ "current": current })).await;
    }

    /// Signs in on a new device.
    pub async fn sign_in(&self, password: &str) -> Client {
        let device = self.guest();
        let answer = device.signin("POST", "login", json!({ "password": password })).await;
        assert!(answer["visitor"].is_object(), "{answer}");
        device
    }

    /// Takes an invitation on a new device, and every account that comes with it.
    pub async fn accept(&self, code: &Value, password: &str) -> Client {
        let device = self.join(code, password).await;
        device.agree().await;
        device
    }

    /// Takes an invitation on a new device and nothing more.
    pub async fn join(&self, code: &Value, password: &str) -> Client {
        let device = self.guest();
        device.ok("POST", "/invitation", json!({ "code": code, "password": password })).await;
        device
    }

    /// Lets in every account that somebody has offered.
    pub async fn agree(&self) {
        for offer in self.state().await["offers"].as_array().into_iter().flatten() {
            self.act(json!({ "do": "answerOffer", "account": offer["account"], "agree": true })).await;
        }
    }

    /// Invites somebody who sees these accounts, and takes the invitation for them.
    pub async fn invites(&self, name: &str, accounts: &[&str]) -> Client {
        let mut sees = vec![];
        for account in accounts {
            sees.push(self.account(account).await["id"].clone());
        }
        let link = self.act(json!({ "do": "invite", "name": name, "sees": sees })).await;
        self.accept(&link["code"], &format!("{name} mag das meer")).await
    }

    /// Shares an account with just these people, who all want to see it.
    pub async fn share(&self, account: &str, with: &[&Client]) {
        let mut ids = vec![];
        for person in with {
            ids.push(person.id().await);
        }
        self.act(json!({ "do": "share", "account": self.account(account).await["id"], "with": ids })).await;
        for person in with {
            person.agree().await;
        }
    }

    /// The number of the person who is signed in.
    pub async fn id(&self) -> Value {
        self.state().await["person"]["id"].clone()
    }

    /// A request to the sign-in that has to work.
    pub async fn signin(&self, method: &str, path: &str, body: Value) -> Value {
        self.ok(method, &format!("/signin/v1/{path}"), body).await
    }

    /// Status and code of a request to the sign-in that is turned down.
    pub async fn barred(&self, method: &str, path: &str, body: Value) -> (u16, String) {
        let (status, answer) = self.send(method, &format!("/signin/v1/{path}"), body).await;
        assert!(!status.is_success(), "{method} {path}: {status} {answer}");
        (status.as_u16(), answer["error"].as_str().unwrap_or_default().to_owned())
    }

    pub async fn is_in(&self) -> bool {
        self.send("GET", "/state", Value::Null).await.0 == StatusCode::OK
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.cookies.lock().unwrap().iter().find(|c| c.name == name).map(|c| c.value.clone())
    }

    /// Puts a cookie in by hand.
    pub fn plant(&self, name: &str, value: &str) {
        self.cookies.lock().unwrap().push(Cookie { name: name.to_owned(), value: value.to_owned(), path: "/".to_owned() });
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
        let (head, body) = self.answer(method, path, headers, Body::from(body)).await.into_parts();
        (head.status, head.headers, body.collect().await.unwrap().to_bytes().to_vec())
    }

    /// A request during which every session ends: it is let in, and its body
    /// arrives when nobody is signed in any more.
    pub async fn ending(&self, method: &str, path: &str, kind: &str, body: Vec<u8>) -> StatusCode {
        self.meanwhile("DELETE FROM session", method, path, kind, body).await
    }

    /// A request whose body arrives after this change to the database.
    pub async fn meanwhile(&self, sql: &'static str, method: &str, path: &str, kind: &str, body: Vec<u8>) -> StatusCode {
        let app = self.app.clone();
        let late = futures_util::stream::once(async move {
            app.db().execute(sql, []).unwrap();
            Ok::<_, std::convert::Infallible>(body)
        });
        self.answer(method, path, &[("content-type", kind)], Body::from_stream(late)).await.status()
    }

    /// Listens for changes as an open page does.
    pub async fn news(&self) -> News {
        let answer = self.answer("GET", "/events", &[], Body::empty()).await;
        assert_eq!(answer.status(), StatusCode::OK);
        News(answer.into_body())
    }

    /// An answer of which nothing has been read so far.
    pub async fn opened(&self, path: &str) -> Response {
        self.answer("GET", path, &[], Body::empty()).await
    }

    pub async fn answer(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Body) -> Response {
        let mut request = Request::builder().method(method).uri(format!("/api{path}"));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if !headers.iter().any(|(name, _)| *name == "accept-language") {
            request = request.header(header::ACCEPT_LANGUAGE, "de");
        }
        let cookies = cookies_for(&self.cookies.lock().unwrap(), &format!("/api{path}"));
        if !cookies.is_empty() {
            request = request.header(header::COOKIE, cookies);
        }
        if let Some(address) = self.address {
            request = request.extension(ConnectInfo(std::net::SocketAddr::from((address, 50000))));
        }
        let response = self.router.clone().oneshot(request.body(body).unwrap()).await.unwrap();
        for set in response.headers().get_all(header::SET_COOKIE) {
            keep(&mut self.cookies.lock().unwrap(), set.to_str().unwrap());
        }
        response
    }

    /// Sends text fields and then a file, as a form on a page does.
    pub async fn upload(&self, path: &str, fields: &[(&str, &str)], file: &[u8]) -> (StatusCode, Value) {
        let (status, _, bytes) = self.full("POST", path, FORM, form(fields, file)).await;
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

    /// Lets the time pass in which a change can be taken back.
    pub fn later(&self) {
        self.app.db().execute("UPDATE temp.undo SET at = at - 601", []).unwrap();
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

pub struct News(Body);

impl News {
    /// The next message, or None once there will be no more.
    pub async fn next(&mut self) -> Option<String> {
        let frame = tokio::time::timeout(Duration::from_secs(5), self.0.frame()).await.expect("no word and no end");
        frame.map(|f| String::from_utf8(f.unwrap().into_data().unwrap().to_vec()).unwrap())
    }
}

pub const FORM: &str = "multipart/form-data; boundary=cut";

pub fn form(fields: &[(&str, &str)], file: &[u8]) -> Vec<u8> {
    let mut body = vec![];
    for (name, text) in fields {
        body.extend_from_slice(format!("--cut\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{text}\r\n").as_bytes());
    }
    body.extend_from_slice(b"--cut\r\ncontent-disposition: form-data; name=\"file\"; filename=\"x\"\r\n\r\n");
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n--cut--\r\n");
    body
}

#[derive(Clone)]
struct Cookie {
    name: String,
    value: String,
    path: String,
}

fn cookies_for(all: &[Cookie], path: &str) -> String {
    let path = path.split('?').next().unwrap();
    let fits = |c: &&Cookie| c.path == "/" || path.strip_prefix(&c.path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    all.iter().filter(fits).map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ")
}

fn keep(all: &mut Vec<Cookie>, set: &str) {
    let (pair, rest) = set.split_once("; ").unwrap();
    let (name, value) = pair.split_once('=').unwrap();
    let path = rest.split("; ").find_map(|r| r.strip_prefix("Path=")).unwrap();
    all.retain(|c| c.name != name || c.path != path);
    if !rest.contains("Max-Age=0") {
        all.push(Cookie { name: name.to_owned(), value: value.to_owned(), path: path.to_owned() });
    }
}

/// What the server prints while this lives.
pub struct Console {
    lines: Arc<Mutex<Vec<u8>>>,
    _guard: DefaultGuard,
}

struct Tape(Arc<Mutex<Vec<u8>>>);

impl io::Write for Tape {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Console {
    pub fn open() -> Console {
        let lines = Arc::new(Mutex::new(vec![]));
        let tape = lines.clone();
        let printer = tracing_subscriber::fmt().with_ansi(false).with_writer(move || Tape(tape.clone())).finish();
        Console { lines, _guard: tracing::subscriber::set_default(printer) }
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.lines.lock().unwrap().clone()).unwrap()
    }

    /// The reset codes printed so far, oldest first.
    pub fn codes(&self) -> Vec<String> {
        let shaped = |w: &&str| w.len() == 14 && w.split('-').count() == 3 && w.split('-').all(|part| part.len() == 4);
        self.text().split_whitespace().map(|w| w.trim_end_matches(['.', ','])).filter(shaped).map(str::to_owned).collect()
    }
}

/// The code an authenticator app shows, `ahead` steps of 30 seconds from now.
pub fn totp(secret: &str, ahead: i64) -> String {
    let secret = data_encoding::BASE32_NOPAD.decode(secret.as_bytes()).unwrap();
    let step = jiff::Timestamp::now().as_second() / 30 + ahead;
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &secret);
    let mac = aws_lc_rs::hmac::sign(&key, &step.to_be_bytes());
    let from = (mac.as_ref()[19] & 15) as usize;
    let number = u32::from_be_bytes(mac.as_ref()[from..from + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", number % 1_000_000)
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
    stalled: Mutex<Vec<String>>,
    held: Arc<tokio::sync::Mutex<()>>,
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

    /// Keeps every answer back for as long as the guard lives.
    pub async fn hold(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.told.held.clone().lock_owned().await
    }

    /// Never answers this, by method and path.
    pub fn stall(&self, what: &str) {
        self.told.stalled.lock().unwrap().push(what.to_owned());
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
    if told.stalled.lock().unwrap().contains(&what) {
        return std::future::pending().await;
    }
    drop(told.held.lock().await);
    let (status, text) = answer.unwrap_or_else(|| (404, format!("nobody told the fake about {what}").into_bytes()));
    (StatusCode::from_u16(status).unwrap(), [(header::CONTENT_TYPE, "application/json")], text).into_response()
}
