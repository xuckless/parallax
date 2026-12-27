// The attach (hello with a token first, one reply per id, a deadline past the step's own) follows longbridge/nsh
// crates/nsh-dev/src/attach.rs @ 138a434c (v0.10.0). Copyright 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE-APACHE. Dropped: the WebSocket, the list of hosts.

//! The client's end: `cargo parallax inspect`'s connection to one app.

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use crate::Error;
use crate::listener::{read_frame, write_frame};
use crate::protocol::{
    AppInfo, AppMessage, ClientMessage, MAX_FRAME, MAX_WAIT_MS, Outcome, PROTOCOL_VERSION, Request,
};
use crate::session::Token;

/// How long the app may take to accept the connection and the token.
const ATTACH_TIMEOUT: Duration = Duration::from_secs(5);
/// How long an answer may take: the longest wait there is, and the way there and back.
const REPLY_TIMEOUT: Duration = Duration::from_millis(MAX_WAIT_MS + 15_000);

/// An attached client.
pub struct Client {
    stream: TcpStream,
    next: u64,
    /// The app that answers.
    pub app: AppInfo,
}

impl Client {
    /// Attaches to the listener on `port` of this machine's loopback.
    pub fn attach(port: u16, token: &Token) -> Result<Self, Error> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut stream = TcpStream::connect_timeout(&address, ATTACH_TIMEOUT)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(ATTACH_TIMEOUT))?;
        write_frame(
            &mut stream,
            &ClientMessage::Attach {
                protocol: PROTOCOL_VERSION,
                token: token.as_str().to_owned(),
            },
        )?;
        match read_frame(&mut stream, MAX_FRAME)? {
            AppMessage::Attached { app } => {
                stream.set_read_timeout(Some(REPLY_TIMEOUT))?;
                Ok(Self {
                    stream,
                    next: 1,
                    app,
                })
            }
            AppMessage::Refused { message } => Err(Error::Refused(message)),
            AppMessage::Reply { .. } => Err(Error::Closed),
        }
    }

    /// Sends `request` and waits for its answer.
    pub fn request(&mut self, window: Option<u64>, request: Request) -> Result<Outcome, Error> {
        let id = self.next;
        self.next += 1;
        write_frame(
            &mut self.stream,
            &ClientMessage::Request {
                id,
                window,
                request,
            },
        )?;
        loop {
            match read_frame(&mut self.stream, MAX_FRAME)? {
                AppMessage::Reply { id: of, outcome } if of == id => return Ok(outcome),
                AppMessage::Refused { message } => return Err(Error::Refused(message)),
                // An answer to a request given up on.
                AppMessage::Reply { .. } | AppMessage::Attached { .. } => {}
            }
        }
    }
}
