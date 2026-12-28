//! What goes over a connection, in small parts and with a limit on how long the
//! other side may leave the app waiting.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::BoxError;
use axum::body::{Body, Bytes, HttpBody};
use hyper::body::{Frame, SizeHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Sleep, sleep};

/// How much is handed on at a time.
const PART: usize = 16 << 10;

/// Gives up on somebody who moves fewer than `least` bytes in the time `stall`
/// while the app waits for them. Waiting for the app itself does not count.
pub struct Pace {
    stall: Duration,
    least: usize,
    moved: usize,
    end: Option<Pin<Box<Sleep>>>,
}

impl Pace {
    pub fn new(stall: Duration, least: usize) -> Pace {
        Pace { stall, least, moved: 0, end: None }
    }

    fn moved(&mut self, bytes: usize) {
        self.moved += bytes;
        if self.moved >= self.least {
            self.rest();
        }
    }

    fn rest(&mut self) {
        self.moved = 0;
        self.end = None;
    }

    fn wait(&mut self, cx: &mut Context<'_>) -> Poll<io::Error> {
        let stall = self.stall;
        let end = self.end.get_or_insert_with(|| Box::pin(sleep(stall)));
        end.as_mut().poll(cx).map(|()| io::ErrorKind::TimedOut.into())
    }
}

/// A connection that ends when nobody reads what is sent.
pub struct Line<S> {
    inner: S,
    pace: Pace,
}

impl<S> Line<S> {
    pub fn new(inner: S, pace: Pace) -> Line<S> {
        Line { inner, pace }
    }

    fn sent(&mut self, cx: &mut Context<'_>, sent: Poll<io::Result<usize>>) -> Poll<io::Result<usize>> {
        match sent {
            Poll::Ready(Ok(bytes)) => self.pace.moved(bytes),
            Poll::Ready(Err(_)) => {}
            Poll::Pending => return self.pace.wait(cx).map(Err),
        }
        sent
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Line<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, into: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, into)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Line<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        let sent = Pin::new(&mut self.inner).poll_write(cx, bytes);
        self.sent(cx, sent)
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, parts: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let sent = Pin::new(&mut self.inner).poll_write_vectored(cx, parts);
        self.sent(cx, sent)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    /// Everything there was to send has gone out by then.
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.pace.rest();
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// The body of a request. Tiny pieces are put together first, since each one
/// takes more memory than what it brings.
pub struct Incoming<B> {
    inner: B,
    pace: Pace,
    got: Vec<u8>,
}

impl<B> Incoming<B> {
    pub fn new(inner: B, pace: Pace) -> Incoming<B> {
        Incoming { inner, pace, got: vec![] }
    }

    fn part(&mut self) -> Frame<Bytes> {
        Frame::data(std::mem::take(&mut self.got).into_boxed_slice().into())
    }
}

impl<B: HttpBody<Data = Bytes, Error: Into<BoxError>> + Unpin> HttpBody for Incoming<B> {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        while self.got.len() < PART {
            match Pin::new(&mut self.inner).poll_frame(cx) {
                Poll::Ready(Some(Ok(frame))) => {
                    if let Ok(data) = frame.into_data() {
                        self.pace.moved(data.len());
                        self.got.extend_from_slice(&data);
                    }
                }
                Poll::Ready(Some(Err(e))) => return Poll::Ready(Some(Err(e.into()))),
                Poll::Ready(None) if self.got.is_empty() => return Poll::Ready(None),
                Poll::Ready(None) => break,
                Poll::Pending => return self.pace.wait(cx).map(|e| Some(Err(e.into()))),
            }
        }
        Poll::Ready(Some(Ok(self.part())))
    }

    fn is_end_stream(&self) -> bool {
        self.got.is_empty() && self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        with(self.inner.size_hint(), self.got.len())
    }
}

/// What is kept for as long as an answer is on its way.
pub trait Kept: Send + Unpin + 'static {
    /// The answer takes this many bytes of memory from here on.
    fn weigh(&mut self, _bytes: usize) {}
}

/// An answer that goes out in parts, so that what it `keeps` is let go only
/// when nearly all of it has been read.
pub struct Outgoing<K> {
    inner: Body,
    rest: Bytes,
    keeps: K,
}

impl<K: Kept> Outgoing<K> {
    pub fn body(inner: Body, keeps: K) -> Body {
        Body::new(Outgoing { inner, rest: Bytes::new(), keeps })
    }
}

impl<K: Kept> HttpBody for Outgoing<K> {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        if self.rest.is_empty() {
            match ready!(Pin::new(&mut self.inner).poll_frame(cx)) {
                Some(Ok(frame)) if frame.data_ref().is_some_and(|data| data.len() > PART) => {
                    self.rest = frame.into_data().unwrap_or_default();
                    let size = self.rest.len();
                    self.keeps.weigh(size);
                }
                other => return Poll::Ready(other),
            }
        }
        let size = self.rest.len().min(PART);
        // A slice would keep all of it in memory until the last part is out.
        let part = Bytes::copy_from_slice(&self.rest.split_to(size));
        Poll::Ready(Some(Ok(Frame::data(part))))
    }

    fn is_end_stream(&self) -> bool {
        self.rest.is_empty() && self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        with(self.inner.size_hint(), self.rest.len())
    }
}

fn with(mut hint: SizeHint, more: usize) -> SizeHint {
    let (lower, upper) = (hint.lower() + more as u64, hint.upper().map(|u| u + more as u64));
    hint = SizeHint::new();
    hint.set_lower(lower);
    if let Some(upper) = upper {
        hint.set_upper(upper);
    }
    hint
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::*;

    /// Sends more than what fits to somebody who reads `bytes` every second.
    async fn sent_to_a_reader_of(bytes: usize) -> io::Result<()> {
        let (ours, mut theirs) = duplex(50);
        let mut line = Line::new(ours, Pace::new(Duration::from_secs(10), 50));
        tokio::spawn(async move {
            let mut part = vec![0; bytes];
            while theirs.read_exact(&mut part).await.is_ok() {
                sleep(Duration::from_secs(1)).await;
            }
        });
        line.write_all(&[7; 1000]).await
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_reader_has_as_long_as_it_takes() {
        assert!(sent_to_a_reader_of(6).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_reader_who_takes_next_to_nothing_is_given_up() {
        assert_eq!(sent_to_a_reader_of(1).await.unwrap_err().kind(), io::ErrorKind::TimedOut);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_between_two_answers_counts_for_nothing() {
        let (ours, mut theirs) = duplex(50);
        let mut line = Line::new(ours, Pace::new(Duration::from_secs(10), 50));
        for _ in 0..2 {
            let mut part = [0; 60];
            let (sent, read) = tokio::join!(
                async {
                    line.write_all(&[7; 60]).await?;
                    line.flush().await
                },
                async {
                    sleep(Duration::from_secs(8)).await;
                    theirs.read_exact(&mut part).await
                }
            );
            assert!(sent.is_ok() && read.is_ok());
            sleep(Duration::from_secs(60)).await;
        }
    }
}
