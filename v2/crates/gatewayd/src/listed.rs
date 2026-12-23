//! The gateway's listener for the machines (#7348): on a machine of a machines list of more than one, the gateway
//! listens on this machine's listed private address too (`--machines <list> --machine <name>`), where machine 1's
//! front and relay reach a world placed here (#6540's route). There it answers only a source the list names, read at
//! each connection as the directory's private listener does (#6539): any other gets 403 at once, nothing read from it,
//! and is closed. Loopback is unchanged. An address that is not up yet at start is bound once it is, while loopback
//! serves (#7520, [`serve_when_up`]); refused sources are counted and logged at most once a minute.

use axum::serve::{Listener, ListenerExt};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;

/// The answer to a source the machines list does not name: written without reading anything, then closed.
pub const NOT_LISTED: &[u8] = b"HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nContent-Length: 21\r\nConnection: close\r\n\r\nnot-a-listed-machine\n";

/// Each answer written to `stream` goes at once (#10045). As a connection comes, a small one written right after another
/// is held until the first is acknowledged: a client heard its second answer a round trip late, or 40 ms late over
/// loopback.
fn at_once(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
}

/// The gateway's own `listener`, whose connections send each answer at once, as those of [`Listed`] do.
pub fn prompt(listener: TcpListener) -> impl Listener<Io = TcpStream, Addr = SocketAddr> {
    listener.tap_io(|s| at_once(s))
}

/// A listener that hands on only the connections from a listed machine.
pub struct Listed {
    inner: TcpListener,
    machines: PathBuf,
    owner: u32,
}

impl Listed {
    /// `inner`, letting in only the machines `machines` lists (a list root owns, or `SOULS_MACHINES_OWNER`'s user).
    pub fn new(inner: TcpListener, machines: PathBuf) -> Listed {
        Listed::owned_by(inner, machines, machines::owner())
    }

    /// [`Listed::new`] with the list belonging to user `owner`.
    pub fn owned_by(inner: TcpListener, machines: PathBuf, owner: u32) -> Listed {
        Listed {
            inner,
            machines,
            owner,
        }
    }
}

impl Listener for Listed {
    type Io = TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (TcpStream, SocketAddr) {
        loop {
            let (stream, peer) = match self.inner.accept().await {
                Ok(c) => c,
                // Out of descriptors, or a connection reset before it was taken: the next one, a moment later.
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    continue;
                }
            };
            if machines::listed_as(&self.machines, peer.ip(), self.owner) {
                at_once(&stream);
                return (stream, peer);
            }
            let _ = stream.try_write(NOT_LISTED);
            static REFUSED: listen::Refused = listen::Refused::new();
            if let Some(refused) = REFUSED.count(crate::unix_now()) {
                eprintln!(
                    "gatewayd: refused a connection from {}: not a listed machine ({refused} so far)",
                    peer.ip()
                );
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.inner.local_addr()
    }
}

/// Serves `app` on the machines' listener `at` (from [`listen::first`]) for the machines `machines` lists, until
/// `closing` turns true. At once when its address was up at start, else from a thread that binds it with `bind` once it
/// is up (#7520), saying so through `say`; the caller's own listener serves meanwhile.
pub fn serve_when_up<B>(
    at: listen::Private,
    machines: PathBuf,
    owner: u32,
    app: axum::Router,
    mut closing: watch::Receiver<bool>,
    say: crate::Log,
    bind: B,
) -> JoinHandle<()>
where
    B: Fn(SocketAddr) -> std::io::Result<std::net::TcpListener> + Send + 'static,
{
    let (up, bound) = oneshot::channel();
    listen::when_up_with(
        at,
        bind,
        move |line| say(line),
        move |l| {
            let _ = up.send(l);
        },
    );
    tokio::spawn(async move {
        let l = tokio::select! {
            l = bound => match l {
                Ok(l) => l,
                Err(_) => return,
            },
            _ = closing.wait_for(|c| *c) => return,
        };
        let inner = match l
            .set_nonblocking(true)
            .and_then(|()| TcpListener::from_std(l))
        {
            Ok(inner) => inner,
            Err(e) => {
                eprintln!("gatewayd: the machines' listener: {e}");
                return;
            }
        };
        if let Ok(at) = inner.local_addr() {
            println!("listening on {at} for the listed machines");
        }
        let stopped = async move {
            let _ = closing.wait_for(|c| *c).await;
        };
        if let Err(e) = axum::serve(Listed::owned_by(inner, machines, owner), app)
            .with_graceful_shutdown(stopped)
            .await
        {
            eprintln!("gatewayd: the machines' listener: {e}");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn get(at: SocketAddr) -> String {
        let mut s = TcpStream::connect(at).await.unwrap();
        let _ = s
            .write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .await;
        let mut out = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut out)).await;
        String::from_utf8_lossy(&out).into_owned()
    }

    /// #7348 A2: on the machines' listener, an unlisted source gets 403 and the router never sees it; a listed one is
    /// served.
    #[tokio::test]
    async fn t7348_only_a_listed_source_reaches_the_gateway() {
        let dir = std::env::temp_dir().join(format!("gatewayd-listed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::fs::metadata(&dir).unwrap().uid();
        let list = |name: &str, address: &str| {
            let f = dir.join(name);
            std::fs::write(
                &f,
                format!(r#"{{"schema": "souls/machines/1", "machines": {{"m1": {{"address": "{address}"}}}}}}"#),
            )
            .unwrap();
            // The list must be its owner's alone, whatever the umask.
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
            f
        };
        let serve = |machines: PathBuf| async move {
            let inner = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = inner.local_addr().unwrap();
            let app =
                axum::Router::new().route("/", axum::routing::get(|| async { "the gateway" }));
            tokio::spawn(async move {
                let _ = axum::serve(Listed::owned_by(inner, machines, me), app).await;
            });
            at
        };
        let refused = serve(list("other.json", "10.0.0.9")).await;
        let answer = get(refused).await;
        assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
        assert!(
            answer.ends_with("not-a-listed-machine\n") && !answer.contains("the gateway"),
            "{answer}"
        );
        let let_in = serve(list("me.json", "127.0.0.1")).await;
        let answer = get(let_in).await;
        assert!(
            answer.starts_with("HTTP/1.1 200") && answer.ends_with("the gateway"),
            "{answer}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #10045: a connection of either listener sends each answer at once, not once the one before it is acknowledged.
    #[tokio::test]
    async fn a_connection_sends_each_answer_at_once() {
        async fn sends_at_once(
            mut listener: impl Listener<Io = TcpStream, Addr = SocketAddr>,
        ) -> bool {
            let at = listener.local_addr().unwrap();
            let (_client, (served, _)) = tokio::join!(TcpStream::connect(at), listener.accept());
            served.nodelay().unwrap()
        }
        let dir = std::env::temp_dir().join(format!("gatewayd-at-once-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::fs::metadata(&dir).unwrap().uid();
        let list = dir.join("me.json");
        std::fs::write(
            &list,
            r#"{"schema": "souls/machines/1", "machines": {"m1": {"address": "127.0.0.1"}}}"#,
        )
        .unwrap();
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o644)).unwrap();
        let bound = || TcpListener::bind("127.0.0.1:0");
        assert!(sends_at_once(prompt(bound().await.unwrap())).await);
        let listed = Listed::owned_by(bound().await.unwrap(), list, me);
        assert!(sends_at_once(listed).await);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #7520: a machines' address that is not up at start (here four binds refused as not up yet) does not stop the
    /// gateway: the call returns at once, the address is bound once it is up and serves the listed machines there.
    #[tokio::test]
    async fn t7520_a_machines_address_that_comes_up_late_is_served_once_it_is() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::{Arc, Mutex};
        let dir = std::env::temp_dir().join(format!("gatewayd-late-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::fs::metadata(&dir).unwrap().uid();
        let list = dir.join("me.json");
        std::fs::write(
            &list,
            r#"{"schema": "souls/machines/1", "machines": {"m1": {"address": "127.0.0.1"}}}"#,
        )
        .unwrap();
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o644)).unwrap();
        // a port taken from now on by a socket that listens only once the fifth bind is given it: let go meanwhile, a
        // test running beside this one could take it (#9548)
        let held = tokio::net::TcpSocket::new_v4().unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let at = held.local_addr().unwrap();
        let held = Mutex::new(Some(held));
        let runtime = tokio::runtime::Handle::current();
        let tries = Arc::new(AtomicU64::new(0));
        let bind = {
            let tries = tries.clone();
            move |a: SocketAddr| {
                assert_eq!(a, at);
                if tries.fetch_add(1, Ordering::SeqCst) < 4 {
                    return Err(std::io::Error::from(std::io::ErrorKind::AddrNotAvailable));
                }
                let _in = runtime.enter();
                let held = held.lock().unwrap().take().expect("bound once");
                held.listen(1024)?.into_std()
            }
        };
        let said = Arc::new(Mutex::new(Vec::<String>::new()));
        let say: crate::Log = {
            let said = said.clone();
            Arc::new(move |line| said.lock().unwrap().push(line.to_string()))
        };
        let first = listen::first_with(at, &bind).unwrap();
        assert!(matches!(first, listen::Private::Later(_)));
        let app = axum::Router::new().route("/", axum::routing::get(|| async { "the gateway" }));
        let (closing, closed) = watch::channel(false);
        let served = serve_when_up(first, list, me, app, closed, say, bind);
        assert!(
            TcpStream::connect(at).await.is_err(),
            "nothing listens before the address is up"
        );
        let mut answer = String::new();
        for _ in 0..100 {
            if TcpStream::connect(at).await.is_ok() {
                answer = get(at).await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(
            answer.starts_with("HTTP/1.1 200") && answer.ends_with("the gateway"),
            "{answer}"
        );
        assert_eq!(tries.load(Ordering::SeqCst), 5);
        let said = said.lock().unwrap().join("\n");
        assert!(
            said.contains("is not up yet") && said.contains("is up after 5 tries"),
            "{said}"
        );
        closing.send_replace(true);
        let _ = tokio::time::timeout(Duration::from_secs(5), served).await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
