//! The one door to services on the internet.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::{Attempt, Policy};
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

/// The most an answer may hold, which is far above twenty years of bookings in
/// one piece.
const LARGEST: usize = 64 << 20;

pub struct Outside {
    client: Client,
    /// Reaches nothing but the internet.
    guarded: Client,
    instead: Option<Url>,
}

impl Default for Outside {
    fn default() -> Outside {
        let client = || Client::builder().timeout(Duration::from_secs(60)).user_agent("CashCalibur");
        // A proxy would look names up itself, past the resolver.
        let guarded = client().dns_resolver(PublicOnly).redirect(Policy::none()).no_proxy().build();
        // Keys go along in headers that reqwest would hand on to another host.
        let same_host = Policy::custom(|to| if stays(&to) { Policy::default().redirect(to) } else { to.stop() });
        Outside { client: client().redirect(same_host).build().unwrap_or_default(), guarded: guarded.expect("a client that loads no files"), instead: None }
    }
}

impl Outside {
    pub fn instead(url: &str) -> Outside {
        Outside { instead: Url::parse(url).ok(), ..Outside::default() }
    }

    pub fn get(&self, url: &str) -> RequestBuilder {
        self.request(Method::GET, url)
    }

    pub fn post(&self, url: &str) -> RequestBuilder {
        self.request(Method::POST, url)
    }

    pub fn request(&self, method: Method, url: &str) -> RequestBuilder {
        self.client.request(method, self.place(url))
    }

    /// For an address the user typed, which must not lead into the network
    /// the server stands in.
    pub fn typed(&self, method: Method, url: &str) -> Result<RequestBuilder> {
        Ok(self.guarded.request(method, self.place(public(url)?.as_str())))
    }

    /// For an address a browser gave, which is held to the same.
    pub fn push(&self, url: &str) -> RequestBuilder {
        self.guarded.post(self.place(url)).timeout(Duration::from_secs(15))
    }

    /// An address that does not parse goes on as it is and fails when sent.
    fn place(&self, url: &str) -> String {
        let (Some(instead), Ok(mut to)) = (&self.instead, Url::parse(url)) else { return url.to_owned() };
        // The scheme goes last, since the port of the old one may not fit it.
        let done = to.set_host(instead.host_str()).is_ok() && to.set_port(instead.port()).is_ok() && to.set_scheme(instead.scheme()).is_ok();
        if done { to.into() } else { url.to_owned() }
    }
}

/// Whether a redirect leads on within the same service, at most from HTTP to
/// HTTPS.
fn stays(to: &Attempt) -> bool {
    let Some(from) = to.previous().last() else { return false };
    let safer = from.scheme() == "http" && to.url().scheme() == "https" && from.host_str() == to.url().host_str();
    safer || from.origin() == to.url().origin()
}

/// Endings that only mean something in the network around the server.
const INSIDE: [&str; 7] = [".local", ".localhost", ".internal", ".lan", ".home", ".arpa", ".fritz.box"];

/// Whether a name can only belong to something in that network.
pub fn inside(name: &str) -> bool {
    !name.contains('.') || INSIDE.iter().any(|end| name.ends_with(end))
}

/// Turns down everything but HTTPS to a host on the internet.
pub fn public(url: &str) -> Result<Url> {
    let wrong = Error::Invalid("address_wrong");
    let Ok(url) = Url::parse(url.trim()) else { return Err(wrong) };
    let host = url.host_str().unwrap_or_default();
    let reachable = match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(ip) => is_public(ip),
        Err(_) => !inside(host.trim_end_matches('.')),
    };
    if reachable && url.scheme() == "https" && url.username().is_empty() && url.password().is_none() { Ok(url) } else { Err(wrong) }
}

/// Sorts out private addresses at the moment of connecting, so a name that
/// changes its address after a check gains nothing.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| is_public(a.ip())).collect();
            if found.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(|| is_public_v6(ip) && !is_beside(ip), is_public_v4),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    match ip.octets() {
        [0 | 10 | 127 | 224.., ..] => false,
        [100, b, ..] => !(64..128).contains(&b),
        [169, 254, ..] | [192, 168, ..] | [192, 0, 0 | 2, _] | [192, 88, 99, _] => false,
        [172, b, ..] => !(16..32).contains(&b),
        [198, 18 | 19, ..] | [198, 51, 100, _] | [203, 0, 113, _] => false,
        _ => true,
    }
}

/// Only 2000::/3 is given out. Within it Teredo and 6to4 carry an IPv4 address
/// of any kind.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    match ip.segments() {
        [0x2001, 0 | 0xdb8, ..] | [0x2002, ..] => false,
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

/// Whether a device has its address from the same line as this server. The
/// router shields it from the internet but not from here.
fn is_beside(ip: Ipv6Addr) -> bool {
    // Connecting sends nothing and only picks the address to send from.
    let own = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).and_then(|socket| {
        socket.connect((ip, 443))?;
        socket.local_addr()
    });
    matches!(own, Ok(SocketAddr::V6(own)) if on_one_line(*own.ip(), ip))
}

/// A line gets a prefix of 56 bits, which a router divides among its networks.
fn on_one_line(a: Ipv6Addr, b: Ipv6Addr) -> bool {
    a.to_bits() >> 72 == b.to_bits() >> 72
}

/// Sends a request and sorts what can go wrong into what the user can do about
/// it.
pub async fn send(request: RequestBuilder) -> Result<Response> {
    accept(reach(request).await?)
}

/// Sends a request to a service whose refusals the caller wants to see.
pub async fn reach(request: RequestBuilder) -> Result<Response> {
    request.send().await.map_err(|e| {
        tracing::warn!("{}", e.without_url());
        Error::Upstream("service_down")
    })
}

pub fn accept(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    tracing::warn!("{} answered {status}", response.url().host_str().unwrap_or_default());
    Err(refusal(status))
}

pub fn refusal(status: StatusCode) -> Error {
    Error::Upstream(match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => "access_refused",
        StatusCode::TOO_MANY_REQUESTS => "service_busy",
        _ => "service_down",
    })
}

pub async fn json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
    read(send(request).await?).await
}

pub async fn read<T: DeserializeOwned>(response: Response) -> Result<T> {
    read_within(response, LARGEST).await
}

pub async fn read_within<T: DeserializeOwned>(response: Response, largest: usize) -> Result<T> {
    let answer = bytes(response, largest).await?;
    serde_json::from_slice(&answer).map_err(|e| {
        tracing::warn!("{e}");
        Error::Upstream("service_unclear")
    })
}

pub async fn text(request: RequestBuilder) -> Result<String> {
    let answer = bytes(send(request).await?, LARGEST).await?;
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

/// Reads an answer that must not be larger than this many bytes.
pub async fn bytes(mut response: Response, largest: usize) -> Result<Vec<u8>> {
    let mut all = vec![];
    while let Some(part) = response.chunk().await.map_err(|_| Error::Upstream("service_down"))? {
        if part.len() > largest - all.len() {
            tracing::warn!("{} sent more than {largest} bytes", response.url().host_str().unwrap_or_default());
            return Err(Error::Upstream("service_unclear"));
        }
        all.extend_from_slice(&part);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::response::{IntoResponse, Redirect};
    use axum::routing::get;

    use super::*;

    #[test]
    fn a_typed_address_has_to_be_https_on_the_internet() {
        for good in ["https://fints.example.com/pin", " https://fints.example.com:3000/ ", "https://93.184.215.14/", "https://[2606:4700::1111]/"] {
            assert!(public(good).is_ok(), "{good}");
        }
        for bad in [
            "http://fints.example.com/",
            "ftp://fints.example.com/",
            "fints.example.com",
            "https://someone:secret@fints.example.com/",
            "https://localhost/",
            "https://router:8443/",
            "https://nas.local/",
            "https://nas.home.arpa./",
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://10.1.2.3/",
            "https://100.64.0.1/",
            "https://169.254.169.254/latest",
            "https://172.20.0.2/",
            "https://192.168.1.1/",
            "https://0.0.0.0/",
            "https://[::1]/",
            "https://[::ffff:192.168.1.1]/",
            "https://[fe80::1]/",
            "https://[fd00::1]/",
            "https://[2002:c0a8:0101::1]/",
        ] {
            assert_eq!(public(bad).unwrap_err().code(), "address_wrong", "{bad}");
        }
    }

    #[tokio::test]
    async fn a_name_that_leads_home_is_not_connected() {
        assert!(PublicOnly.resolve("localhost".parse().unwrap()).await.is_err());
    }

    #[test]
    fn an_address_from_the_line_of_this_server_is_not_the_internet() {
        let same = |a: &str, b: &str| on_one_line(a.parse().unwrap(), b.parse().unwrap());
        assert!(same("2003:e1:1234:5600::5", "2003:e1:1234:5600:aaaa::9"));
        assert!(same("2003:e1:1234:5600::5", "2003:e1:1234:5677::9"), "another network behind the same router");
        assert!(!same("2003:e1:1234:5600::5", "2003:e1:1234:5700::9"));
    }

    /// A service that answers every path with this.
    async fn service(answer: impl IntoResponse + Clone + Send + Sync + 'static) -> (String, Arc<AtomicUsize>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let answers = move || {
            count.fetch_add(1, Ordering::Relaxed);
            async move { answer.clone() }
        };
        let router = Router::new().route("/moved", get(|| async { Redirect::temporary("/") })).fallback(answers);
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        (url, asked)
    }

    #[tokio::test]
    async fn a_redirect_does_not_take_a_key_to_another_host() {
        let (other, asked) = service("a secret of the house").await;
        let (first, _) = service(Redirect::temporary(&other)).await;
        let answer = send(Outside::default().get(&first).header("x-api-key", "mine")).await;
        assert_eq!((answer.unwrap_err().code(), asked.load(Ordering::Relaxed)), ("service_down", 0));
        assert!(send(Outside::default().get(&format!("{other}/moved"))).await.is_ok(), "within one service it may");
    }

    #[tokio::test]
    async fn an_answer_that_is_too_large_is_not_read_to_the_end() {
        let (url, _) = service("four".repeat(1000)).await;
        let read = async |largest| bytes(send(Outside::default().get(&url)).await?, largest).await.map(|all| all.len());
        assert_eq!(read(4000).await.unwrap(), 4000);
        assert_eq!(read(3999).await.unwrap_err().code(), "service_unclear");
    }
}
