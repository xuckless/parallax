//! The app's end of the connection, and the dev server's for its page: a loopback listener that shows its token's holder
//! what it is asked for, and anyone else nothing. Frames are a `u32` length (big endian) and that many bytes of JSON.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::time::Duration;

use serde::{Serialize, de::DeserializeOwned};

use crate::protocol::{
    AppInfo, AppMessage, ClientMessage, Failure, MAX_ATTACH_FRAME, MAX_FRAME, Outcome,
    PROTOCOL_VERSION,
};
use crate::session::Token;
use crate::{Error, Job};

/// How long a connection may take to show its token.
const ATTACH_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a client may leave an answer unread.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
/// Connections at once; one more is closed as it comes.
const MAX_CONNECTIONS: usize = 8;

/// Listens on a free port of 127.0.0.1 and hands each request to `take`, on the connection's own thread. A connection's
/// requests come one after the other, each after the last one's answer. Returns the port; listens until the process
/// ends.
pub fn listen(
    app: AppInfo,
    token: Token,
    take: impl Fn(Job) + Send + Sync + 'static,
) -> Result<u16, Error> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let shared = Arc::new((app, token, take));
    let open = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("parallax-inspect".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let (shared, open) = (shared.clone(), open.clone());
                if open.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
                    open.fetch_sub(1, Ordering::AcqRel);
                    continue;
                }
                std::thread::spawn(move || {
                    let (app, token, take) = &*shared;
                    // How a connection ends is the client's business: it sees the same.
                    let _ = serve(stream, app, token, take);
                    open.fetch_sub(1, Ordering::AcqRel);
                });
            }
        })?;
    Ok(port)
}

/// One connection, until it closes.
fn serve(
    mut stream: TcpStream,
    app: &AppInfo,
    token: &Token,
    take: &impl Fn(Job),
) -> Result<(), Error> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(ATTACH_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    // Until the token is right, every end is the same: closed, with nothing said.
    let ClientMessage::Attach {
        protocol,
        token: given,
    } = read_frame(&mut stream, MAX_ATTACH_FRAME)?
    else {
        return Ok(());
    };
    if !token.matches(&given) {
        return Ok(());
    }
    if protocol != PROTOCOL_VERSION {
        let message = format!(
            "the app speaks inspect protocol {PROTOCOL_VERSION}, this cargo parallax {protocol}: use the cargo parallax \
             of the app's parallax version"
        );
        return write_frame(&mut stream, &AppMessage::Refused { message });
    }
    write_frame(&mut stream, &AppMessage::Attached { app: app.clone() })?;
    stream.set_read_timeout(None)?;
    while let ClientMessage::Request {
        id,
        window,
        request,
    } = read_frame(&mut stream, MAX_FRAME)?
    {
        let (answer, answered) = mpsc::channel();
        take(Job {
            window,
            request,
            reply: Box::new(move |outcome| {
                // The client may have hung up meanwhile.
                let _ = answer.send(outcome);
            }),
        });
        let outcome = answered.recv().unwrap_or(Outcome::Failed {
            error: Failure::Gone,
        });
        write_frame(&mut stream, &AppMessage::Reply { id, outcome })?;
    }
    Ok(())
}

/// Reads one message of at most `limit` bytes; a longer one is refused by its length, before any of it is read.
pub(crate) fn read_frame<T: DeserializeOwned>(
    stream: &mut impl Read,
    limit: usize,
) -> Result<T, Error> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).map_err(closed)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > limit {
        return Err(Error::TooLong(length));
    }
    let mut text = vec![0; length];
    stream.read_exact(&mut text).map_err(closed)?;
    Ok(serde_json::from_slice(&text)?)
}

/// Writes one message.
pub(crate) fn write_frame(stream: &mut impl Write, message: &impl Serialize) -> Result<(), Error> {
    let text = serde_json::to_vec(message)?;
    let length = u32::try_from(text.len())
        .ok()
        .filter(|_| text.len() <= MAX_FRAME)
        .ok_or(Error::TooLong(text.len()))?;
    // In one write, so the length does not travel in a packet of its own.
    let mut frame = Vec::with_capacity(text.len() + 4);
    frame.extend(length.to_be_bytes());
    frame.extend(text);
    stream.write_all(&frame).map_err(closed)
}

/// The other end hung up, as one error however the system says it.
fn closed(error: std::io::Error) -> Error {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    match error.kind() {
        UnexpectedEof | ConnectionReset | ConnectionAborted | BrokenPipe => Error::Closed,
        _ => Error::Io(error),
    }
}
