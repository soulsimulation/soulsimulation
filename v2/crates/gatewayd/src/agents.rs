//! Latest agent presence delivered in acknowledgment order to the alarm daemon (#6531).
//! Socket callbacks only replace a watch value; one task owns transport and retries failed delivery.
//! Positive presence is reconciled periodically across gateway lifetimes; zero is transition-only.
//!
//! The daemon refuses a world that has no folder on its machine (`no name`): one archived, set aside or moved while its
//! gateway runs on. No agent loses anything by it: the daemon wakes no such world whatever it is told, and an alarm it
//! heard no count for is started, never held back. So a count not taken is offered again less and less often
//! ([`STEPS`]), at once when it changes, and the log says when that began, at once when the reason changes, every hour
//! while it lasts ([`REMIND`]) and when it ended. A daemon that is down, or takes the count and never answers
//! ([`SILENT`]), is said by the same rule.

use std::{future::Future, io, path::PathBuf, pin::pin, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::watch,
    time::Instant,
};

use crate::wake::{AGAIN, STEPS};

/// The least time between two tries, however often the count changes.
const RETRY: Duration = STEPS[0];
// Well inside the daemon's ten-minute quiet interval. An old gateway's fully read zero may still
// reach the daemon after that gateway exits and its replacement has already acknowledged one.
const REASSERT: Duration = Duration::from_secs(60);

/// A count still not taken is said again this often.
const REMIND: Duration = Duration::from_secs(60 * 60);
/// A daemon that has not answered a count for this long is said to be silent; the count waits on.
const SILENT: Duration = Duration::from_secs(60);

pub fn start(socket: PathBuf, name: String) -> crate::Agents {
    let (tx, rx) = watch::channel(None);
    let world = name.clone();
    let send = move |n| {
        let (socket, name) = (socket.clone(), name.clone());
        async move { tell(&socket, &name, n).await }
    };
    tokio::spawn(run(rx, send, move |line| {
        eprintln!("gatewayd: {world}: {line}");
    }));
    Arc::new(move |n| {
        tx.send_replace(Some(n));
    })
}

/// A spell in which the daemon takes no count.
struct Untaken {
    since: Instant,
    tries: usize,
    /// The reason last written, and when.
    told: Option<(String, Instant)>,
}

impl Untaken {
    fn begins() -> Self {
        Self {
            since: Instant::now(),
            tries: 0,
            told: None,
        }
    }

    /// Writes the reason when it is the first, another than the last one written, or [`REMIND`] old.
    fn say(&mut self, why: &str, log: &mut impl FnMut(&str)) {
        match &self.told {
            Some((last, at)) if last == why && at.elapsed() < REMIND => return,
            Some(_) => log(&format!(
                "agents-not-acknowledged still ({why}): {} failed tries in {} s",
                self.tries,
                self.since.elapsed().as_secs()
            )),
            None => log(&format!(
                "agents-not-acknowledged ({why}); tried until it is, and said then"
            )),
        }
        self.told = Some((why.to_owned(), Instant::now()));
    }
}

async fn run<F, Fut>(
    mut latest: watch::Receiver<Option<usize>>,
    mut send: F,
    mut log: impl FnMut(&str),
) where
    F: FnMut(usize) -> Fut,
    Fut: Future<Output = io::Result<()>>,
{
    let mut acknowledged = None;
    let mut reassert_at = Instant::now() + REASSERT;
    let mut untaken: Option<Untaken> = None;
    loop {
        let wanted = *latest.borrow_and_update();
        if wanted == acknowledged {
            tokio::select! {
                changed = latest.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                _ = tokio::time::sleep_until(reassert_at), if wanted.is_some_and(|n| n > 0) => {
                    acknowledged = None;
                }
            }
            continue;
        }
        let Some(n) = wanted else { continue };
        let answer = {
            let mut sending = pin!(send(n));
            loop {
                tokio::select! {
                    answer = &mut sending => break answer,
                    () = tokio::time::sleep(SILENT) => untaken
                        .get_or_insert_with(Untaken::begins)
                        .say("the alarm daemon gives no answer", &mut log),
                }
            }
        };
        match answer {
            Ok(()) => {
                acknowledged = Some(n);
                reassert_at = Instant::now() + REASSERT;
                if let Some(spell) = untaken.take() {
                    log(&format!(
                        "agents-acknowledged again after {} failed tries in {} s",
                        spell.tries,
                        spell.since.elapsed().as_secs()
                    ));
                }
            }
            Err(e) => {
                // Delivery may have reached the daemon before its connection failed. Even if the desired
                // value returns to the previously acknowledged one, it must now be delivered again.
                acknowledged = None;
                let spell = untaken.get_or_insert_with(Untaken::begins);
                spell.tries += 1;
                spell.say(&e.to_string(), &mut log);
                let wait = STEPS.get(spell.tries - 1).copied().unwrap_or(AGAIN);
                tokio::time::sleep(RETRY).await;
                tokio::select! {
                    changed = latest.changed() => {
                        if changed.is_err() {
                            return;
                        }
                    }
                    () = tokio::time::sleep(wait - RETRY) => {}
                }
            }
        }
    }
}

async fn tell(socket: &std::path::Path, name: &str, n: usize) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket).await?;
    stream
        .write_all(format!("agents {name} {n}\n").as_bytes())
        .await?;
    // Do not abandon a submitted request on a response timeout: the daemon could still handle that old
    // count after a newer connection. It bounds line ingestion to 2s, then replies after handling. There
    // is no end-to-end ack deadline; a stalled daemon must resume or close before the next count is sent.
    let mut answer = Vec::new();
    BufReader::new(stream.take(256))
        .read_until(b'\n', &mut answer)
        .await?;
    match answer.as_slice() {
        b"ok\n" => Ok(()),
        [] => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the alarm daemon closed with no answer",
        )),
        b"no name\n" => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the alarm daemon answers \"no name\": this world has no folder among the machine's worlds, \
             so nothing can wake it",
        )),
        other => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "the alarm daemon answers {:?}",
                String::from_utf8_lossy(other).trim_end()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{pin::Pin, sync::Mutex, task::Poll};
    use tokio::{io::AsyncBufReadExt, net::UnixListener, sync::oneshot};

    async fn poll_once<F: Future>(mut future: Pin<&mut F>) -> Poll<F::Output> {
        std::future::poll_fn(|cx| Poll::Ready(future.as_mut().poll(cx))).await
    }

    #[tokio::test]
    async fn a_reconnect_cannot_overtake_the_unacknowledged_zero() {
        let (tx, rx) = watch::channel(Some(0));
        let sent = Arc::new(Mutex::new(Vec::new()));
        let held = sent.clone();
        let worker = run(
            rx,
            move |n| {
                let (answer, wait) = oneshot::channel();
                held.lock().unwrap().push((n, answer));
                async move { wait.await.unwrap() }
            },
            |_| {},
        );
        tokio::pin!(worker);
        assert!(poll_once(worker.as_mut()).await.is_pending());
        tx.send_replace(Some(1));
        assert!(poll_once(worker.as_mut()).await.is_pending());
        assert_eq!(sent.lock().unwrap().len(), 1, "one transport in flight");
        let (n, answer) = sent.lock().unwrap().remove(0);
        assert_eq!(n, 0);
        answer.send(Ok(())).unwrap();
        assert!(poll_once(worker.as_mut()).await.is_pending());
        let (n, answer) = sent.lock().unwrap().remove(0);
        assert_eq!(n, 1, "latest state follows the old acknowledgment");
        // Several transitions while this request is pending collapse to the latest value.
        tx.send_replace(Some(0));
        tx.send_replace(Some(1));
        answer.send(Ok(())).unwrap();
        assert!(poll_once(worker.as_mut()).await.is_pending());
        assert!(sent.lock().unwrap().is_empty());
        drop(tx);
        worker.await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_replacement_reasserts_presence_after_an_old_gateways_zero_arrives_late() {
        let (old_tx, old_rx) = watch::channel(Some(0));
        let request = Arc::new(Mutex::new(None));
        let held = request.clone();
        let mut old_worker = Box::pin(run(
            old_rx,
            move |n| {
                let (answer, wait) = oneshot::channel();
                *held.lock().unwrap() = Some((n, answer));
                async move { wait.await.unwrap() }
            },
            |_| {},
        ));
        assert!(poll_once(old_worker.as_mut()).await.is_pending());
        // The daemon has read the line but not enqueued it. Losing the gateway does not cancel that line.
        drop(old_worker);
        drop(old_tx);

        let applied = Arc::new(Mutex::new(Vec::new()));
        let received = applied.clone();
        let (tx, rx) = watch::channel(Some(0));
        let mut replacement = Box::pin(run(
            rx,
            move |n| {
                received.lock().unwrap().push(n);
                std::future::ready(Ok(()))
            },
            |_| {},
        ));
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        tx.send_replace(Some(1));
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        assert_eq!(*applied.lock().unwrap(), [0, 1]);

        let (old_count, old_answer) = request.lock().unwrap().take().unwrap();
        applied.lock().unwrap().push(old_count);
        assert!(old_answer.send(Ok(())).is_err(), "old gateway is gone");
        assert_eq!(applied.lock().unwrap().last(), Some(&0));
        tokio::time::advance(REASSERT / 2).await;
        // Coalesced transitions must not postpone the periodic reassertion.
        tx.send_replace(Some(0));
        tx.send_replace(Some(1));
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        tokio::time::advance(REASSERT / 2).await;
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        assert_eq!(*applied.lock().unwrap(), [0, 1, 0, 1]);
        tokio::time::advance(REASSERT).await;
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        assert_eq!(*applied.lock().unwrap(), [0, 1, 0, 1, 1]);

        // A normal detach sends zero once. Reconciliation must not continually reset the quiet interval.
        tx.send_replace(Some(0));
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        tokio::time::advance(Duration::from_secs(20 * 60)).await;
        assert!(poll_once(replacement.as_mut()).await.is_pending());
        assert_eq!(*applied.lock().unwrap(), [0, 1, 0, 1, 1, 0]);
        drop(tx);
        replacement.await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_count_refused_for_ten_minutes_is_one_line_at_its_begin_and_one_at_its_end() {
        let (tx, rx) = watch::channel(Some(0));
        let (answer, sent, lines) = (
            Arc::new(Mutex::new(Some("connection refused"))),
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(Vec::new())),
        );
        let (now, held, said) = (answer.clone(), sent.clone(), lines.clone());
        let worker = tokio::spawn(run(
            rx,
            move |n| {
                held.lock().unwrap().push(n);
                std::future::ready(
                    now.lock()
                        .unwrap()
                        .map_or(Ok(()), |w| Err(io::Error::other(w))),
                )
            },
            move |line| said.lock().unwrap().push(line.to_owned()),
        ));
        tokio::time::sleep(Duration::from_secs(3)).await;
        *answer.lock().unwrap() = Some("no name");
        tokio::time::sleep(Duration::from_secs(597)).await;
        let tries = sent.lock().unwrap().len();
        assert!((20..30).contains(&tries), "seldom, not never: {tries}");
        assert_eq!(
            *lines.lock().unwrap(),
            [
                "agents-not-acknowledged (connection refused); tried until it is, and said then",
                "agents-not-acknowledged still (no name): 5 failed tries in 3 s",
            ],
            "the other reason at once, the same one not again"
        );
        // An agent that comes is told of at once, whatever the wait had grown to.
        *answer.lock().unwrap() = None;
        tx.send_replace(Some(1));
        tokio::time::sleep(RETRY * 2).await;
        assert_eq!(sent.lock().unwrap().last(), Some(&1));
        assert_eq!(
            lines.lock().unwrap().last().unwrap(),
            &format!("agents-acknowledged again after {tries} failed tries in 600 s")
        );
        assert_eq!(lines.lock().unwrap().len(), 3);
        drop(tx);
        worker.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_count_untaken_for_hours_is_said_every_hour_and_a_silent_daemon_too() {
        for (silent, tries) in [(false, 127), (true, 0)] {
            let (tx, rx) = watch::channel(Some(1));
            let lines = Arc::new(Mutex::new(Vec::new()));
            let said = lines.clone();
            let worker = tokio::spawn(run(
                rx,
                move |_| async move {
                    if silent {
                        std::future::pending::<()>().await;
                    }
                    Err(io::Error::other("connection refused"))
                },
                move |line| said.lock().unwrap().push(line.to_owned()),
            ));
            tokio::time::sleep(Duration::from_secs(3 * 3600 - 60)).await;
            let lines = lines.lock().unwrap();
            assert_eq!(lines.len(), 3, "{lines:?}");
            assert!(
                lines[1].starts_with("agents-not-acknowledged still ("),
                "{}",
                lines[1]
            );
            let says = if silent {
                "gives no answer"
            } else {
                "connection refused"
            };
            assert!(lines.iter().all(|line| line.contains(says)), "{lines:?}");
            assert!(
                lines[1].contains(&format!(": {tries} failed tries in 36")),
                "{}",
                lines[1]
            );
            drop(tx);
            worker.abort();
        }
    }

    #[tokio::test]
    async fn a_refusal_says_what_the_daemon_answered() {
        let (socket, listener) = Socket::new();
        for (answer, says) in [
            ("no name\n", "no folder among the machine's worlds"),
            ("no gone\n", "answers \"no gone\""),
            ("", "closed with no answer"),
        ] {
            let (told, ()) = tokio::join!(tell(&socket.0, "test-world", 2), async {
                let (line, mut reader) = receive(&listener).await;
                assert_eq!(line, "agents test-world 2\n");
                reader.get_mut().write_all(answer.as_bytes()).await.unwrap();
            });
            let why = told.unwrap_err().to_string();
            assert!(why.contains(says), "{why}");
        }
    }

    struct Socket(PathBuf);
    impl Socket {
        fn new() -> (Self, UnixListener) {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "agents-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let listener = UnixListener::bind(&path).unwrap();
            (Self(path), listener)
        }
    }
    impl Drop for Socket {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    async fn receive(listener: &UnixListener) -> (String, tokio::io::BufReader<UnixStream>) {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = tokio::io::BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        (line, reader)
    }

    #[tokio::test]
    async fn failed_transport_retries_the_latest_state_without_another_transition() {
        let (socket, listener) = Socket::new();
        let (tx, rx) = watch::channel(Some(0));
        let path = socket.0.clone();
        let worker = tokio::spawn(run(
            rx,
            move |n| {
                let path = path.clone();
                async move { tell(&path, "test-world", n).await }
            },
            |_| {},
        ));
        tokio::time::timeout(Duration::from_secs(3), async {
            let (line, first) = receive(&listener).await;
            assert_eq!(line, "agents test-world 0\n");
            tx.send_replace(Some(1));
            drop(first); // EOF before acknowledgment: the old zero is not retried.
            let (line, mut second) = receive(&listener).await;
            assert_eq!(line, "agents test-world 1\n");
            second.get_mut().write_all(b"no\n").await.unwrap();
            drop(second); // Refusal also must not cache the attempted one as acknowledged.
            let (line, mut third) = receive(&listener).await;
            assert_eq!(line, "agents test-world 1\n");
            third.get_mut().write_all(b"ok\n").await.unwrap();
            tx.send_replace(Some(0));
            let (line, fourth) = receive(&listener).await;
            assert_eq!(line, "agents test-world 0\n");
            tx.send_replace(Some(1));
            drop(fourth); // Zero may have applied: the earlier acknowledgment of one is now obsolete.
            let (line, mut fifth) = receive(&listener).await;
            assert_eq!(line, "agents test-world 1\n");
            fifth.get_mut().write_all(b"ok\n").await.unwrap();
            drop(tx);
            worker.await.unwrap();
        })
        .await
        .unwrap();
    }
}
