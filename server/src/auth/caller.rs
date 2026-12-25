use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};

use anyhow::Context;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{HeaderMap, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use ipnet::IpNet;
use jiff::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::app::App;
use crate::error::Result;

/// The address a request comes from.
pub struct Source {
    pub address: IpAddr,
    /// A proxy nobody has named makes everybody look alike.
    pub shared: bool,
}

impl Source {
    pub fn of(proxies: &[IpNet], peer: SocketAddr, headers: &HeaderMap) -> Source {
        let peer = peer.ip().to_canonical();
        let address = behind(proxies, peer, headers);
        Source { address, shared: address == peer && headers.contains_key("x-forwarded-for") }
    }
}

/// Where a request comes from and what it brings along.
pub struct Caller {
    headers: HeaderMap,
    pub address: Option<IpAddr>,
    /// The address, unless a proxy nobody has named makes everybody look alike.
    pub origin: Option<IpAddr>,
}

impl FromRequestParts<App> for Caller {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Caller, Infallible> {
        let source = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| Source::of(&app.proxies, c.0, &parts.headers));
        let address = source.as_ref().map(|s| s.address);
        Ok(Caller { address, origin: source.filter(|s| !s.shared).map(|s| s.address), headers: parts.headers.clone() })
    }
}

/// Reads addresses and networks separated by commas.
pub fn proxies(list: &str) -> anyhow::Result<Vec<IpNet>> {
    let read = |one: &str| one.parse().or_else(|_| one.parse::<IpAddr>().map(IpNet::from)).with_context(|| format!("{one} is not an address"));
    list.split(',').map(str::trim).filter(|one| !one.is_empty()).map(read).collect()
}

/// The last address on the way here that is not one of our proxies. Anybody
/// can send the header, so it only counts from them.
fn behind(proxies: &[IpNet], peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    let ours = |ip: IpAddr| proxies.iter().any(|p| p.contains(&ip));
    let lists: Vec<&str> = headers.get_all("x-forwarded-for").iter().filter_map(|v| v.to_str().ok()).collect();
    let mut last = peer;
    for hop in lists.iter().rev().flat_map(|list| list.rsplit(',')) {
        if !ours(last) {
            break;
        }
        let Ok(hop) = hop.trim().parse::<IpAddr>() else { break };
        last = hop.to_canonical();
    }
    last
}

impl Caller {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    pub fn https(&self) -> bool {
        self.header("x-forwarded-proto") == Some("https")
    }

    fn cookie(&self, name: &str) -> Option<&str> {
        self.header(header::COOKIE.as_str())?.split("; ").find_map(|c| c.strip_prefix(name)?.strip_prefix('='))
    }
}

pub struct Cookie {
    pub name: &'static str,
    pub path: &'static str,
    pub seconds: i64,
}

impl Cookie {
    /// Browsers only take these prefixes over HTTPS, which keeps a neighbour
    /// on the same domain from planting the cookie.
    fn full_name(&self, https: bool) -> String {
        let prefix = match self.path {
            _ if !https => "",
            "/" => "__Host-",
            _ => "__Secure-",
        };
        format!("{prefix}{}", self.name)
    }

    pub fn read<'a>(&self, caller: &'a Caller) -> Option<&'a str> {
        caller.cookie(&self.full_name(caller.https()))
    }

    pub fn set(&self, caller: &Caller, value: &str) -> String {
        self.written(caller, value, self.seconds)
    }

    pub fn clear(&self, caller: &Caller) -> String {
        self.written(caller, "", 0)
    }

    fn written(&self, caller: &Caller, value: &str, seconds: i64) -> String {
        let secure = if caller.https() { "; Secure" } else { "" };
        format!("{}={value}; Path={}; HttpOnly; SameSite=Strict; Max-Age={seconds}{secure}", self.full_name(caller.https()), self.path)
    }

    /// Hands the browser something to keep that it can neither read nor change.
    pub fn seal<T: Serialize>(&self, app: &App, caller: &Caller, what: &T) -> Result<String> {
        let until = Timestamp::now().as_second() + self.seconds;
        Ok(self.set(caller, &BASE64.encode(app.vault.seal(&(self.name, until, what))?)))
    }

    /// What `seal` has handed out, unless its time is up.
    pub fn open<T: DeserializeOwned>(&self, app: &App, caller: &Caller) -> Option<T> {
        let sealed = BASE64.decode(self.read(caller)?).ok()?;
        let (name, until, what) = app.vault.unseal::<(String, i64, T)>(&sealed).ok()?;
        (name == self.name && Timestamp::now().as_second() < until).then_some(what)
    }
}
