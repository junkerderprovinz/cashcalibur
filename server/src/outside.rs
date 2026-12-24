//! The one door to services on the internet.

use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

pub struct Outside {
    client: Client,
    instead: Option<Url>,
}

impl Default for Outside {
    fn default() -> Outside {
        let client = Client::builder().timeout(Duration::from_secs(60)).user_agent("CoinTriumph").build();
        Outside { client: client.unwrap_or_default(), instead: None }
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

    /// An address that does not parse goes on as it is and fails when sent.
    fn place(&self, url: &str) -> String {
        let (Some(instead), Ok(mut to)) = (&self.instead, Url::parse(url)) else { return url.to_owned() };
        // The scheme goes last, since the port of the old one may not fit it.
        let done = to.set_host(instead.host_str()).is_ok() && to.set_port(instead.port()).is_ok() && to.set_scheme(instead.scheme()).is_ok();
        if done { to.into() } else { url.to_owned() }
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
