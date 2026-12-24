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

pub async fn send(request: RequestBuilder) -> Result<Response> {
    sort(reach(request).await?)
}

/// Sends a request and returns whatever comes back, for services whose refusals
/// need a closer look.
pub async fn reach(request: RequestBuilder) -> Result<Response> {
    request.send().await.map_err(|e| {
        tracing::warn!("{}", e.without_url());
        Error::Upstream("service_down")
    })
}

pub fn sort(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    tracing::warn!("{} answered {status}", response.url().host_str().unwrap_or_default());
    Err(refusal(status))
}

/// Sorts what can go wrong into what the user can do about it.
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
