//! What `m2` prints (AGENT-13): written to standard output or standard error, and dropped once nobody
//! reads it any more (`m2 listen … | head`), so the command's work goes on to its end. std's own
//! `println!` panics there. The `print!` and `println!` of `main.rs` come here.

use std::io::{ErrorKind, Write};
use std::sync::atomic::{AtomicBool, Ordering};

static GONE: AtomicBool = AtomicBool::new(false);

/// Print `text`, then `end`, to standard output.
pub fn out(text: &str, end: &str) {
    if !put(std::io::stdout().lock(), text, end) {
        GONE.store(true, Ordering::Relaxed);
    }
}

/// Print `text`, then `end`, to standard error.
pub fn err(text: &str, end: &str) {
    put(std::io::stderr().lock(), text, end);
}

/// Whether standard output lost its reader: a command that runs until it is stopped ends then.
pub fn gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

/// Whether `to` took them. Any other failure stops `m2`, as std's `println!` does.
fn put(mut to: impl Write, text: &str, end: &str) -> bool {
    match to.write_all(text.as_bytes()).and_then(|()| to.write_all(end.as_bytes())) {
        Ok(()) => true,
        Err(e) if e.kind() == ErrorKind::BrokenPipe => false,
        Err(e) => panic!("failed printing: {e}"),
    }
}
