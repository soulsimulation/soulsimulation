//! Asking for a sleeping world until it is up (#9931).
//!
//! A world that sleeps is started by the machine's alarm daemon (`supervisor::wake`, one line on its local socket) when
//! somebody acts in it ([`crate::world_link::Link`]). One request can be lost: the daemon is being restarted, it serves
//! as many connections as it may, or the start it made never brought the world up. So while the world is away and
//! somebody waits for it, the request is made again: [`AGAIN`] after one the daemon answered, and sooner, in the growing
//! [`STEPS`], after one it did not. Each wait is made longer by a part of its own ([`spread`]), so the gateways of one
//! machine, asking at once after a restart of the daemon, do not ask at once again.
//!
//! The daemon alone says whether a world is started: one an operator stopped, or one that is up, has no sleeping line
//! and is answered `no not-asleep`; one that is archived or held is refused by its launcher at every start. So to ask
//! again brings up nothing that was put away on purpose.
//!
//! Somebody waits while an act is kept unanswered, or while the agent that asked something since the world went away
//! still has its socket open. With nobody waiting nothing is asked, so a world that is only watched sleeps on.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::oneshot;

use crate::Gateway;

/// Asks once for the sleeping world to be started; it must not block. `heard` is given the daemon's answer, and dropped
/// when there was none.
pub type Wake = Arc<dyn Fn(oneshot::Sender<String>) + Send + Sync>;

/// From a request the daemon answered to the next: its own measure of a lost start (`supervisor::wake::WAKE_MAX_US`).
pub const AGAIN: Duration = Duration::from_secs(30);
/// From a request that got no answer to the next, growing; then [`AGAIN`].
pub const STEPS: [Duration; 7] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
];
/// How long a request waits for its answer. The daemon answers in milliseconds; a repeat costs it nothing.
const ANSWER: Duration = Duration::from_secs(5);

/// The wait before the next request: after `silent` requests in a row with no answer, longer by up to a half (`part` of
/// 256ths of that half).
fn wait(silent: usize, part: u8) -> Duration {
    let base = match silent {
        0 => AGAIN,
        n => STEPS.get(n - 1).copied().unwrap_or(AGAIN),
    };
    base + base * u32::from(part) / 512
}

/// This wait's own part, from the system's random source; the whole of it without one.
fn spread() -> u8 {
    let mut part = [u8::MAX];
    let _ = getrandom::fill(&mut part);
    part[0]
}

/// A [`Wake`] that says `wake <world>` to the alarm daemon at `socket`.
pub fn by_daemon(socket: PathBuf, world: String) -> Wake {
    Arc::new(move |heard| {
        let (socket, world) = (socket.clone(), world.clone());
        tokio::spawn(async move {
            match tokio::time::timeout(ANSWER, ask(&socket, &world)).await {
                Ok(Ok(answer)) => {
                    let _ = heard.send(answer);
                }
                Ok(Err(e)) => eprintln!("gatewayd: wake {world}: {e}"),
                Err(_) => eprintln!("gatewayd: wake {world}: no answer"),
            }
        });
    })
}

/// One request and its answer's line.
async fn ask(socket: &Path, world: &str) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(socket).await?;
    stream
        .write_all(format!("wake {world}\n").as_bytes())
        .await?;
    let mut answer = Vec::new();
    stream.take(256).read_to_end(&mut answer).await?;
    // Closed with nothing said: over the daemon's connections, or it ended.
    if !answer.ends_with(b"\n") {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(String::from_utf8_lossy(&answer).trim_end().to_owned())
}

/// Asks again for the world until it is up or nobody waits for it, for as long as the gateway runs. The first request
/// is the link's own, made as the act or the question comes ([`crate::world_link::Link::wanted`]).
pub async fn run(gw: Arc<Gateway>) {
    loop {
        gw.link.wanted().await;
        // Requests in a row with no answer, and starts the daemon made since this spell away began.
        let (mut silent, mut started) = (0usize, 0u32);
        loop {
            if let Some(heard) = gw.link.heard() {
                match heard.await {
                    Ok(answer) => {
                        silent = 0;
                        started += u32::from(answer == "ok");
                    }
                    Err(_) => silent += 1,
                }
            }
            tokio::select! {
                () = tokio::time::sleep(wait(silent, spread())) => {}
                // It was up, or nobody waited, and a new first request was made.
                () = gw.link.wanted() => {
                    (silent, started) = (0, 0);
                    continue;
                }
            }
            if !gw.link.ask_again(|key| gw.holds_socket(key)) {
                break;
            }
            if started.is_power_of_two() {
                (gw.log)(&format!(
                    "the world was asked for, started {started} times and is not up: asked for again"
                ));
            }
        }
    }
}

#[cfg(test)]
#[path = "wake_tests.rs"]
mod tests;
