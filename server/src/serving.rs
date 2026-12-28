//! The connections to the server. Whoever is signed in has a share of their
//! own, which `load` hands out, and strangers push out each other.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, Response, header};
use axum::serve::Listener;
use hyper::body::Incoming as Received;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::AbortHandle;
use tower::ServiceExt;

use crate::auth::block;
use crate::flow::{Incoming, Kept, Line, Outgoing, Pace};

/// The most a connection holds of a request's head, and of an answer.
const BUFFER: usize = 32 << 10;

#[derive(Clone, Copy)]
pub struct Limits {
    /// Connections on which nobody signed in is asking for something.
    pub strangers: usize,
    /// How long a head may take, and a connection may lie idle. Proxies let go
    /// of an idle one after two minutes at the latest and must be the first.
    pub head: Duration,
    /// Whoever sends or reads fewer than `least` bytes in this time is given up.
    pub stall: Duration,
    pub least: usize,
    /// Answers that are compressed at once, which takes a few megabytes each.
    pub packed: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { strangers: 384, head: Duration::from_secs(125), stall: Duration::from_secs(60), least: 32 << 10, packed: 16 }
    }
}

/// Answers on every connection until it is dropped.
pub async fn serve(mut listener: TcpListener, router: Router, limits: Limits) -> Infallible {
    let guests = Arc::new(Guests::default());
    let presses = Arc::new(Semaphore::new(limits.packed));
    loop {
        let (stream, peer) = Listener::accept(&mut listener).await;
        let guest = guests.let_in(peer.ip(), limits.strangers);
        let id = guest.id;
        let talk = tokio::spawn(talk(stream, peer, guest, router.clone(), presses.clone(), limits));
        guests.can_leave(id, talk.abort_handle());
    }
}

async fn talk(stream: TcpStream, peer: SocketAddr, guest: Guest, router: Router, presses: Arc<Semaphore>, limits: Limits) {
    let pace = || Pace::new(limits.stall, limits.least);
    let answer = service_fn(|request: Request<Received>| {
        let mut request = request.map(|body| Body::new(Incoming::new(body, pace())));
        let seat = guest.seat();
        seat.set(false);
        request.extensions_mut().insert(ConnectInfo(peer));
        request.extensions_mut().insert(seat.clone());
        let press = presses.clone().try_acquire_owned().ok();
        if press.is_none() {
            request.headers_mut().remove(header::ACCEPT_ENCODING);
        }
        let router = router.clone();
        async move {
            let Ok(answer) = router.oneshot(request).await;
            let packed = answer.headers().get(header::CONTENT_ENCODING).is_some_and(|how| how != "identity");
            let going = Going { seat, _press: press.filter(|_| packed) };
            Ok::<Response<Body>, Infallible>(answer.map(|body| Outgoing::body(body, going)))
        }
    });
    let mut http = http1::Builder::new();
    http.timer(TokioTimer::new()).header_read_timeout(limits.head).max_buf_size(BUFFER);
    // Whatever ends a connection early is the business of the other side.
    let _ = http.serve_connection(TokioIo::new(Line::new(stream, pace())), answer).await;
}

/// An answer on its way, after which the connection counts as idle.
struct Going {
    seat: Seat,
    _press: Option<OwnedSemaphorePermit>,
}

impl Kept for Going {}

impl Drop for Going {
    fn drop(&mut self) {
        self.seat.set(false);
    }
}

#[derive(Default)]
struct Guests(Mutex<List>);

#[derive(Default)]
struct List {
    next: u64,
    here: HashMap<u64, Entry>,
}

struct Entry {
    address: IpAddr,
    /// When it came, or last asked for something.
    since: Instant,
    known: bool,
    leave: Option<AbortHandle>,
}

/// A connection, for as long as it is open.
struct Guest {
    id: u64,
    guests: Arc<Guests>,
}

/// Lets a request say whose connection it is.
#[derive(Clone)]
pub struct Seat {
    id: u64,
    guests: Arc<Guests>,
}

impl Guests {
    fn list(&self) -> MutexGuard<'_, List> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn let_in(self: &Arc<Self>, address: IpAddr, strangers: usize) -> Guest {
        let mut list = self.list();
        let leaving = list.make_room(strangers);
        list.next += 1;
        let id = list.next;
        list.here.insert(id, Entry { address: block(address.to_canonical()), since: Instant::now(), known: false, leave: None });
        drop(list);
        leaving.iter().for_each(AbortHandle::abort);
        Guest { id, guests: self.clone() }
    }

    fn can_leave(&self, id: u64, leave: AbortHandle) {
        if let Some(entry) = self.list().here.get_mut(&id) {
            entry.leave = Some(leave);
        }
    }
}

impl List {
    /// Takes out strangers until there is a place for one more. An address with
    /// many connections loses its oldest before anybody else does.
    fn make_room(&mut self, strangers: usize) -> Vec<AbortHandle> {
        let mut leaving = vec![];
        loop {
            let mut count: HashMap<IpAddr, usize> = HashMap::new();
            let mut unknown = vec![];
            for (id, entry) in self.here.iter().filter(|(_, e)| !e.known) {
                *count.entry(entry.address).or_default() += 1;
                unknown.push((*id, entry.address, entry.since));
            }
            if unknown.len() < strangers {
                return leaving;
            }
            let Some((id, ..)) = unknown.into_iter().min_by_key(|(id, address, since)| (usize::MAX - count[address], *since, *id)) else { return leaving };
            leaving.extend(self.here.remove(&id).and_then(|e| e.leave));
        }
    }
}

impl Guest {
    fn seat(&self) -> Seat {
        Seat { id: self.id, guests: self.guests.clone() }
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        self.guests.list().here.remove(&self.id);
    }
}

impl Seat {
    /// Somebody signed in is asking, whose share this counts to until the answer
    /// is out.
    pub fn is_known(&self) {
        self.set(true);
    }

    fn set(&self, known: bool) {
        if let Some(entry) = self.guests.list().here.get_mut(&self.id) {
            entry.known = known;
            entry.since = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowd_from_one_address_pushes_out_its_own_connections() {
        let guests = Arc::new(Guests::default());
        let of = |n: u8| IpAddr::from([192, 0, 2, n]);
        let owner = guests.let_in(of(1), 4);
        let crowd: Vec<Guest> = (0..10).map(|_| guests.let_in(of(2), 4)).collect();
        let here = |guest: &Guest| guests.list().here.contains_key(&guest.id);
        assert!(here(&owner));
        assert_eq!(crowd.iter().map(here).collect::<Vec<_>>(), [[false; 7].as_slice(), &[true; 3]].concat());
    }

    #[test]
    fn whoever_is_signed_in_takes_no_place_from_strangers() {
        let guests = Arc::new(Guests::default());
        let address = IpAddr::from([192, 0, 2, 1]);
        let known: Vec<Guest> = (0..3).map(|_| guests.let_in(address, 4)).collect();
        known.iter().for_each(|guest| guest.seat().is_known());
        let strangers: Vec<Guest> = (0..4).map(|_| guests.let_in(address, 4)).collect();
        assert_eq!(guests.list().here.len(), 7);
        drop(strangers);
        assert_eq!(guests.list().here.len(), 3);
    }
}
