//! The one door to services on the internet.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

pub struct Outside {
    client: Client,
    /// For addresses that a client names.
    wary: Client,
    instead: Option<Url>,
}

impl Default for Outside {
    fn default() -> Outside {
        let builder = |seconds| Client::builder().timeout(Duration::from_secs(seconds)).user_agent("CoinTriumph");
        let wary = builder(15).no_proxy().redirect(Policy::none()).dns_resolver(OnlyPublic).build();
        Outside { client: builder(60).build().unwrap_or_default(), wary: wary.unwrap_or_default(), instead: None }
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

    /// Posts to an address from a client, which must not lead into the network
    /// around the server.
    pub fn push(&self, url: &str) -> RequestBuilder {
        self.wary.post(self.place(url))
    }

    pub fn request(&self, method: Method, url: &str) -> RequestBuilder {
        self.client.request(method, self.place(url))
    }

    /// An address that does not parse goes on as it is and fails when sent.
    fn place(&self, url: &str) -> String {
        let (Some(instead), Ok(mut to)) = (&self.instead, Url::parse(url)) else { return url.to_owned() };
        // The scheme goes last, since the port of the old one may not fit it.
        let done = to.set_host(instead.host_str()).is_ok() && to.set_port(instead.port()).is_ok() && to.set_scheme(instead.scheme()).is_ok();
        if done { to.into() } else { url.to_owned() }
    }
}

struct OnlyPublic;

impl Resolve for OnlyPublic {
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
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            let carrier = a == 100 && (64..128).contains(&b);
            let special = a == 0 || a >= 224 || a == 198 && (b == 18 || b == 19) || ip.octets().starts_with(&[192, 0, 0]);
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_documentation() || carrier || special)
        }
        // Everything public is in 2000::/3, where 2002::/16 hides an IPv4 address.
        IpAddr::V6(ip) => ip.segments()[0] & 0xe000 == 0x2000 && ip.segments()[0] != 0x2002 && !ip.segments().starts_with(&[0x2001, 0xdb8]),
    }
}

/// Sends a request and sorts what can go wrong into what the user can do about
/// it.
pub async fn send(request: RequestBuilder) -> Result<Response> {
    let response = request.send().await.map_err(|e| {
        tracing::warn!("{}", e.without_url());
        Error::Upstream("service_down")
    })?;
    match response.status() {
        s if s.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Error::Upstream("access_refused")),
        StatusCode::TOO_MANY_REQUESTS => Err(Error::Upstream("service_busy")),
        s => {
            tracing::warn!("{} answered {s}", response.url().host_str().unwrap_or_default());
            Err(Error::Upstream("service_down"))
        }
    }
}

pub async fn json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
    send(request).await?.json().await.map_err(|e| {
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
    fn addresses_of_the_own_network_are_not_public() {
        for inside in
            ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fe80::1", "fd00::1", "::ffff:10.0.0.1"]
        {
            assert!(!is_public(inside.parse().unwrap()), "{inside}");
        }
        for outside in ["93.184.216.34", "2606:2800:220:1::1"] {
            assert!(is_public(outside.parse().unwrap()), "{outside}");
        }
    }
}
