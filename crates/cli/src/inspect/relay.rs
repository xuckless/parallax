//! The web's part: a page can't listen, so it connects to the dev server that serves it (`run web --inspect`) and the
//! server listens in its place, handing each request on. Two tokens keep the two sides apart: the one in the session
//! file, for `cargo parallax inspect`, and the one in the page, which only makes a page the one that answers. Whoever
//! reads the page can't drive it.

use std::net::TcpStream;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use parallax_inspect::protocol::{
    AppInfo, AppMessage, ClientMessage, Failure, MAX_ATTACH_FRAME, MAX_FRAME, MAX_WAIT_MS, Outcome,
    PAGE_TOKEN_META, PROTOCOL_VERSION, PageHello,
};
use parallax_inspect::session::{Session, Token, desktop_folder};
use parallax_inspect::{Error, Job, listener};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Message, WebSocket};

/// How long a page may take to say who it is.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a page may take to answer: the longest wait there is, and some.
const REPLY_TIMEOUT: Duration = Duration::from_millis(MAX_WAIT_MS + 10_000);
/// The names of this machine's loopback, as a browser writes them in `Host`. A page of another name, also one whose DNS
/// points here, gets no connection.
const LOOPBACK_NAMES: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// The page that answers now, the last to connect; `None` before the first.
type Page = Arc<Mutex<Option<mpsc::Sender<Job>>>>;

/// The dev server's end.
pub struct Relay {
    page_token: Token,
    page: Page,
}

/// The parts of the page's WebSocket request that decide.
#[derive(Default)]
pub struct Upgrade {
    pub host: Option<String>,
    pub origin: Option<String>,
    pub key: Option<String>,
}

impl Relay {
    /// Listens for `cargo parallax inspect` and leaves the session's file.
    pub fn open(app: String) -> Result<Self, Error> {
        let app = AppInfo {
            name: app,
            platform: "web".into(),
            pid: std::process::id(),
        };
        let (token, page_token) = (Token::random()?, Token::random()?);
        let page = Page::default();
        let port = listener::listen(app.clone(), token.clone(), {
            let page = page.clone();
            move |job| hand(&page, job)
        })?;
        // The server ends by Ctrl-C and leaves the file; the client removes one whose port nobody has.
        Session { app, port, token }.write(&desktop_folder()?)?;
        Ok(Self { page_token, page })
    }

    /// `html` with the page's token in its head.
    pub fn with_token(&self, html: &[u8]) -> Vec<u8> {
        let page = String::from_utf8_lossy(html);
        let (before, after) = page.split_at(crate::web::after_head(&page));
        format!(
            "{before}\n  <meta name=\"{PAGE_TOKEN_META}\" content=\"{}\">{after}",
            self.page_token.as_str()
        )
        .into_bytes()
    }

    /// Serves a page's WebSocket, whose request head has been read, until it closes or a newer page takes its place.
    /// Refused without a word to anything but this server's own page: another origin, another host name, a wrong token.
    pub fn serve_page(&self, stream: TcpStream, upgrade: &Upgrade) -> Option<()> {
        use std::io::Write;
        let host = upgrade.host.as_deref()?;
        let name = host.rsplit_once(':').map_or(host, |(name, port)| {
            // `[::1]` without a port ends in a bracket, not in digits.
            match port.bytes().all(|b| b.is_ascii_digit()) {
                true => name,
                false => host,
            }
        });
        let own = LOOPBACK_NAMES.contains(&name)
            && upgrade.origin.as_deref() == Some(format!("http://{host}").as_str());
        if !own {
            return None;
        }
        let accept = tungstenite::handshake::derive_accept_key(upgrade.key.as_deref()?.as_bytes());
        write!(
            &stream,
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        )
        .ok()?;
        stream.set_read_timeout(Some(HELLO_TIMEOUT)).ok()?;
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MAX_FRAME))
            .max_frame_size(Some(MAX_FRAME));
        let mut socket = WebSocket::from_raw_socket(stream, Role::Server, Some(limits));
        let hello = read(&mut socket).filter(|text| text.len() <= MAX_ATTACH_FRAME)?;
        let hello: PageHello = serde_json::from_str(&hello).ok()?;
        if !self.page_token.matches(&hello.token) || hello.protocol != PROTOCOL_VERSION {
            return None;
        }
        socket
            .get_ref()
            .set_read_timeout(Some(REPLY_TIMEOUT))
            .ok()?;
        let (page, jobs) = mpsc::channel();
        *self.page.lock().unwrap_or_else(PoisonError::into_inner) = Some(page);
        println!("cargo parallax: the page answers cargo parallax inspect");
        for (id, job) in (1..).zip(jobs) {
            // A page that went away drops the job, which the client is told.
            let outcome = ask(&mut socket, id, &job)?;
            (job.reply)(outcome);
        }
        Some(())
    }
}

/// Sends the page `job` as request `id` and waits for its answer.
fn ask(socket: &mut WebSocket<TcpStream>, id: u64, job: &Job) -> Option<Outcome> {
    let request = ClientMessage::Request {
        id,
        window: job.window,
        request: job.request.clone(),
    };
    let text = serde_json::to_string(&request).ok()?;
    socket.send(Message::text(text)).ok()?;
    loop {
        if let AppMessage::Reply { id: of, outcome } = serde_json::from_str(&read(socket)?).ok()?
            && of == id
        {
            return Some(outcome);
        }
    }
}

/// The next text; `None` once the page is gone or took too long.
fn read(socket: &mut WebSocket<TcpStream>) -> Option<String> {
    loop {
        match socket.read().ok()? {
            Message::Text(text) => return Some(text.to_string()),
            Message::Close(_) => return None,
            _ => {}
        }
    }
}

/// Hands `job` to the page, or says there is none.
fn hand(page: &Page, job: Job) {
    let to = page.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let unsent = match to {
        Some(to) => to.send(job).err().map(|unsent| unsent.0),
        None => Some(job),
    };
    let Some(job) = unsent else { return };
    (job.reply)(Outcome::Failed {
        error: Failure::NotAvailable {
            what: "the page".into(),
            reason: "no browser shows it; open the address cargo parallax run web printed".into(),
        },
    });
}
