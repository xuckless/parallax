//! The dev loop's keys, taken as they are pressed. Ctrl-C keeps its meaning and ends the loop.

use std::io::Read;
use std::sync::mpsc::Sender;

use super::Event;

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Everything that changed, again.
    Reload,
    /// The app, from its start.
    Restart,
    Quit,
}

/// Key → what it does, and how the terminal says so. To add a key: a row.
const KEYS: [(u8, Key, &str); 3] = [
    (b'r', Key::Reload, "r reload"),
    (b'R', Key::Restart, "R restart"),
    (b'q', Key::Quit, "q quit"),
];

pub fn help() -> String {
    KEYS.map(|(_, _, says)| says).join(", ")
}

/// The terminal while it hands over each key at once; dropped, it is as before.
pub struct Terminal {
    #[cfg(unix)]
    before: Option<libc::termios>,
}

/// Sends every key pressed. With no terminal (a script, an agent) keys are the bytes of standard input. On Windows a key
/// counts once Enter follows it.
pub fn listen(events: &Sender<Event>) -> Terminal {
    let events = events.clone();
    std::thread::spawn(move || {
        for byte in std::io::stdin().lock().bytes().map_while(Result::ok) {
            if let Some((_, key, _)) = KEYS.iter().find(|(name, _, _)| *name == byte)
                && events.send(Event::Key(*key)).is_err()
            {
                return;
            }
        }
    });
    Terminal::one_key_at_a_time()
}

#[cfg(unix)]
impl Terminal {
    fn one_key_at_a_time() -> Self {
        let mut before = std::mem::MaybeUninit::<libc::termios>::uninit();
        // SAFETY: `tcgetattr` fills the whole struct when it returns 0, and only then is it read.
        let before = unsafe {
            match libc::tcgetattr(libc::STDIN_FILENO, before.as_mut_ptr()) {
                0 => Some(before.assume_init()),
                _ => None,
            }
        };
        if let Some(mut now) = before {
            // Only waiting for Enter and echoing go: Ctrl-C still interrupts, and output keeps its line ends.
            now.c_lflag &= !(libc::ICANON | libc::ECHO);
            // SAFETY: `now` is a whole termios, from `tcgetattr` above.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &now) };
        }
        Self { before }
    }
}

#[cfg(unix)]
impl Drop for Terminal {
    fn drop(&mut self) {
        if let Some(before) = &self.before {
            // SAFETY: `before` is the termios `tcgetattr` gave for this same descriptor.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, before) };
        }
    }
}

#[cfg(not(unix))]
impl Terminal {
    fn one_key_at_a_time() -> Self {
        Self {}
    }
}
