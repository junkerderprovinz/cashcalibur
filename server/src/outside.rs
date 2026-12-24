//! The one door to services on the internet.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

pub struct Outside {
    client: Client,
    /// Reaches nothing but the internet.
    guarded: Client,
    instead: Option<Url>,
}

impl Default for Outside {
    fn default() -> Outside {
        let client = || Client::builder().timeout(Duration::from_secs(60)).user_agent("CoinTriumph");
        // A proxy would look names up itself, past the resolver.
        let guarded = client().dns_resolver(PublicOnly).redirect(Policy::none()).no_proxy().build();
        Outside { client: client().build().unwrap_or_default(), guarded: guarded.expect("a client that loads no files"), instead: None }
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
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(|| is_public_v6(ip), is_public_v4),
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
    response.json().await.map_err(|e| {
        tracing::warn!("{}", e.without_url());
        Error::Upstream("service_unclear")
    })
}

pub async fn text(request: RequestBuilder) -> Result<String> {
    send(request).await?.text().await.map_err(|_| Error::Upstream("service_down"))
}

#[cfg(test)]
mod tests {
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
}
