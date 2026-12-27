//! #5634, #6395: what a thread the world needs says never holds it up. The clock (its `eprintln!` and `println!` in the
//! `sim` and `worldd` libraries come here, [`line`]), the watchdog, the answers thread's disk-failed exit, the sleep
//! watch and the stream's backup each hand their lines to a printer thread (one per stream), never waiting: a log on a
//! disk that does not answer for ten seconds once stood a world's clock as long, in the middle of a line.
//!
//! A line keeps its place among those said before and after it on its stream. One it cannot take (its queue full, as
//! when stderr is a full pipe nothing reads) is lost, and how many were is said where they would have stood; one it
//! cannot write (no reader) is passed over, so the thread that said it carries on. The end of the process waits for
//! the lines still queued ([`exit`], [`flush`]), at most [`EXIT_WITHIN`], then goes on whatever became of them.
//! Nothing changes stderr's or stdout's own behaviour, or SIGPIPE's.

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::time::{Duration, Instant};

/// Lines queued for a printer at most; past them a line is lost, and counted. A large world's start says some hundreds.
pub const QUEUED: usize = 4096;

/// How long an exit waits for its last lines to be written before it ends the process all the same.
pub const EXIT_WITHIN: Duration = Duration::from_millis(500);

/// Where a line goes.
#[derive(Clone, Copy, Debug)]
pub enum To {
    Out,
    Err,
}

struct Line {
    /// The lines lost since the line before this one was taken.
    lost: u64,
    /// What it says; none for a wait's own mark ([`flush`]).
    text: Option<String>,
    /// Told once the line is written or passed over.
    done: Option<Sender<()>>,
}

/// Each stream's printer's queue (stdout's, stderr's), started at its first line; none if its thread could not start.
/// One each, so a stream nothing reads never costs the other its lines.
static PRINTERS: [OnceLock<Option<SyncSender<Line>>>; 2] = [OnceLock::new(), OnceLock::new()];

/// Each stream's lines lost that no line taken since has told of.
static LOST: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// One line, whole, in one write: stderr has no buffer, so a line written by its parts can be broken off by a stop or
/// by another thread's.
fn write(to: To, mut text: String) {
    text.push('\n');
    let _ = match to {
        To::Out => std::io::stdout().lock().write_all(text.as_bytes()),
        To::Err => std::io::stderr().lock().write_all(text.as_bytes()),
    };
}

fn print(to: To, lines: Receiver<Line>) {
    for l in lines {
        if l.lost > 0 {
            write(
                to,
                format!(
                    "worldd: said.lost: {} lines are not in this log: what it is written to did not keep up",
                    l.lost
                ),
            );
        }
        if let Some(text) = l.text {
            write(to, text);
        }
        if let Some(done) = l.done {
            let _ = done.send(());
        }
    }
}

/// Queues the line, never waiting; given back if there was no room, or no printer.
fn queue(to: To, text: Option<String>, done: Option<Sender<()>>) -> Result<(), Option<String>> {
    let printer = PRINTERS[to as usize].get_or_init(|| {
        let (tx, rx) = sync_channel(QUEUED);
        std::thread::Builder::new()
            .name(format!("said-{to:?}").to_lowercase())
            .spawn(move || print(to, rx))
            .ok()
            .map(|_| tx)
    });
    let Some(p) = printer else { return Err(text) };
    let lost = LOST[to as usize].swap(0, Ordering::Relaxed);
    p.try_send(Line { lost, text, done }).map_err(|e| {
        let (TrySendError::Full(l) | TrySendError::Disconnected(l)) = e;
        LOST[to as usize].fetch_add(l.lost, Ordering::Relaxed);
        l.text
    })
}

/// Whether the stream's printer could not start: a line is then written by the thread that says it, or nobody would.
fn no_printer(to: To) -> bool {
    matches!(PRINTERS[to as usize].get(), Some(None))
}

fn say(to: To, text: String) {
    match queue(to, Some(text), None) {
        Err(Some(text)) if no_printer(to) => write(to, text),
        Err(_) => _ = LOST[to as usize].fetch_add(1, Ordering::Relaxed),
        Ok(()) => {}
    }
}

/// Says `text` on stderr, never waiting.
pub fn err(text: String) {
    say(To::Err, text);
}

/// Says `text` on stdout, never waiting.
pub fn out(text: String) {
    say(To::Out, text);
}

/// What `eprintln!` and `println!` say in this library and in `worldd`'s: the clock's thread never waits
/// ([`crate::commit::mark_clock_thread`]); any other writes the line itself, as the standard ones do.
pub fn line(to: To, text: String) {
    if crate::commit::on_clock() {
        return say(to, text);
    }
    match to {
        To::Out => std::println!("{text}"),
        To::Err => std::eprintln!("{text}"),
    }
}

/// Queues `lines` in order, waiting for room, and waits until they and all that was queued before them on either
/// stream are written; `until` at the latest.
// The wait of a process that ends is real time, off the world's clock.
#[allow(clippy::disallowed_methods)]
fn written(lines: Vec<(To, String)>, until: Instant) {
    let (done, said) = channel();
    let mut waits = 0;
    let lines = lines.into_iter().map(|(to, l)| (to, Some(l)));
    // A stream nothing was said on has no printer, and nothing to wait for.
    let marks = [To::Out, To::Err]
        .into_iter()
        .filter(|to| PRINTERS[*to as usize].get().is_some())
        .map(|to| (to, None));
    for (to, mut text) in lines.chain(marks) {
        while let Err(back) = queue(to, text, Some(done.clone())) {
            text = back;
            if no_printer(to) {
                text.into_iter().for_each(|text| write(to, text));
                break;
            }
            if Instant::now() >= until {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        waits += 1;
    }
    drop(done);
    for _ in 0..waits {
        if said
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
    }
}

/// Waits until every line queued so far is written, `within` at the longest: before a process ends another way than
/// by [`exit`], and before a panic says its own words.
// As [`written`].
#[allow(clippy::disallowed_methods)]
pub fn flush(within: Duration) {
    written(Vec::new(), Instant::now() + within);
}

/// Says `lines` in order on each stream, waits for them and all said before them at most [`EXIT_WITHIN`] in all, and
/// ends the process with `code`.
// As [`written`].
#[allow(clippy::disallowed_methods)]
pub fn exit(code: i32, lines: Vec<(To, String)>) -> ! {
    written(lines, Instant::now() + EXIT_WITHIN);
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};

    /// #6395: this library's own `eprintln!` on a clock waits for nobody, and every line of it is there. This test again
    /// as a child whose stderr nobody reads until it has said more than a pipe holds.
    #[test]
    fn i6395_this_librarys_own_lines_never_hold_the_clock() {
        const CHILD: &str = "SIM_SAID_MACRO";
        const NAME: &str = "said::tests::i6395_this_librarys_own_lines_never_hold_the_clock";
        const SAID: usize = 3_000;
        let line = |k: usize| format!("line {k} of what a clock said while nothing was read");
        if std::env::var_os(CHILD).is_some() {
            let clock = std::thread::spawn(move || {
                crate::commit::mark_clock_thread();
                (0..SAID).for_each(|k| eprintln!("{}", line(k)));
            });
            clock.join().expect("the clock says it all");
            println!("\nall said");
            flush(Duration::from_secs(20));
            return;
        }
        let mut c = Command::new(std::env::current_exe().expect("this test"))
            .args(["--exact", NAME, "--nocapture"])
            .env(CHILD, "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the child runs");
        let mut out = BufReader::new(c.stdout.take().expect("its stdout")).lines();
        let (tx, all_said) = channel();
        let reader = std::thread::spawn(move || {
            let said = out.by_ref().map_while(Result::ok).any(|l| l == "all said");
            let _ = tx.send(said);
            out.for_each(drop);
        });
        let never_waited = all_said.recv_timeout(Duration::from_secs(20)) == Ok(true);
        if !never_waited {
            c.kill().expect("it ends");
        }
        let mut err = String::new();
        let mut from = c.stderr.take().expect("its stderr");
        from.read_to_string(&mut err).expect("its stderr reads");
        c.wait().expect("it ended");
        reader.join().expect("its stdout reads");
        assert!(never_waited, "the clock said it all while nothing was read");
        let told = err.lines().filter(|l| l.starts_with("line "));
        assert!(told.eq((0..SAID).map(line)), "all of it, in order");
    }
}
