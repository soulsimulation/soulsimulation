//! View subscriptions over the gateway (#3292, the prerequisite of V13 #2745). A signed-in socket sends a subscribe
//! frame and receives R4's items for its scope (`worldd::views::subscription`), from the world's view tier on a local
//! socket of its own (`worldd::views::served`), apart from the intents' link.
//!
//! - client → gateway: `{30: {1: [scope, ...], 2: level number, 3: budget}}`, a scope `{1: node}` held for good or
//!   `{2: body}` followed (R4 rule 1). A later subscribe on the same socket replaces it.
//! - gateway → client: `{31: item}`, one of R4's items as its bytes (a grant the server lowered is R4's grant item,
//!   `{1: 5, 2: {1: level, 2: level asked, 3: "souls:over-budget"}}`), or `{32: name}` when the world refused the
//!   request.
//!
//! Items go to the socket that subscribed alone: they are not kept for a resume and never written to a file. The
//! world sends the public entries and those of the audiences the gateway resolves for the socket's grant: today its
//! actor's own principal id (T8 rule 1); the audience nodes it is a member of are the directory's to resolve. A socket
//! whose item queue is full is let go, as a slow stream is (an agent's closed as `agent.behind` at once, #4979); a
//! view socket is also let go once it falls more than `socket::VIEW_BEHIND_MOST` behind its stream, a backlog in the
//! kernel's buffers included (`view.behind`, #4078). A subscription outlives a restart of the world: it is sent again
//! on reconnect, and the new hub opens with its grant.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use replica::effects::Actor;
use replica::encode::{Value, decode, encode};
use replica::ids::Id;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::{Notify, mpsc};

use crate::Gateway;
use crate::token::Grant;

/// A client's subscribe frame's key.
pub const SUBSCRIBE: u64 = 30;
/// An item's key, gateway → client.
pub const ITEM: u64 = 31;
/// A refused subscription's key, gateway → client.
pub const REFUSED: u64 = 32;

const FRAME_MOST: usize = 1 << 20;
const RETRY: Duration = Duration::from_millis(20);

/// The audience ids a grant is in, besides everyone: its actor's own principal id.
pub fn audiences(grant: Grant) -> Vec<Id> {
    let Grant::Actor(a) = grant;
    match a {
        Actor::Soul(id) | Actor::Creator(id) => vec![id],
        Actor::World => Vec::new(),
    }
}

/// The world second of an item, if it is a room's counts (`{1: 4, 3: second}`): the world sends them after everything
/// addressed to the subscriber before that second (#9515).
pub(crate) fn counted(item: &[u8]) -> Option<u64> {
    match decode(item).ok()?.value {
        Value::Map(m) if m.get(&1) == Some(&Value::Uint(4)) => match m.get(&3) {
            Some(Value::Uint(second)) => Some(*second),
            _ => None,
        },
        _ => None,
    }
}

/// A client's subscribe request, if the frame is one.
pub fn request(bytes: &[u8]) -> Option<Value> {
    match decode(bytes).ok()?.value {
        Value::Map(mut m) => m.remove(&SUBSCRIBE),
        _ => None,
    }
}

/// The subscriptions held for sockets, and the link that carries them to the world.
#[derive(Default)]
pub struct Views {
    state: Mutex<State>,
}

/// A subscription: its subscribe frame to the world, its socket's item queue, how an agent's socket is told at once
/// that its queue was full (#4979), its largest item, whose it is, for the log when it is let go (#7045), and the world
/// second of a capture's newest counts, from which it is caught up after the world's link was down (#9515), and how
/// many items wait for its socket ([`Items`]).
type Sub = (
    Vec<u8>,
    mpsc::Sender<Vec<u8>>,
    Option<Arc<Notify>>,
    usize,
    &'static str,
    Option<u64>,
    Arc<AtomicUsize>,
);

/// A socket's items: its queue, and how many wait for the socket (#10045). Those taken from the queue to go in the
/// write under way wait until it is done, so no more waits for a socket that reads slowly than its queue holds.
pub struct Items {
    queue: mpsc::Receiver<Vec<u8>>,
    waiting: Arc<AtomicUsize>,
    joined: usize,
}

impl Items {
    pub(crate) fn new(queue: mpsc::Receiver<Vec<u8>>, waiting: Arc<AtomicUsize>) -> Self {
        Self {
            queue,
            waiting,
            joined: 0,
        }
    }

    /// The next item, once there is one; `None` once the subscription is let go.
    pub async fn recv(&mut self) -> Option<Vec<u8>> {
        let item = self.queue.recv().await?;
        self.waiting.fetch_sub(1, Ordering::Relaxed);
        Some(item)
    }

    /// How many are in the queue now.
    pub(crate) fn queued(&self) -> usize {
        self.queue.len()
    }

    /// The next item if one is in the queue, for the write under way.
    pub(crate) fn join(&mut self) -> Option<Vec<u8>> {
        let item = self.queue.try_recv().ok()?;
        self.joined += 1;
        Some(item)
    }

    /// The write under way is done.
    pub(crate) fn written(&mut self) {
        self.waiting.fetch_sub(self.joined, Ordering::Relaxed);
        self.joined = 0;
    }
}

/// Whose a socket's subscription is, in the log.
const A_SOCKET: &str = "a socket";
/// How many items an away Soul's kept-words capture may have waiting.
const CAPTURED: usize = 512;
/// Whose an away Soul's kept-words capture is (`inbox_runtime`), in the log: not a socket's (#7045).
const A_CAPTURE: &str = "an away Soul's kept-words capture";

#[derive(Default)]
struct State {
    next: u64,
    /// By number.
    subs: BTreeMap<u64, Sub>,
    out: Option<mpsc::UnboundedSender<Vec<u8>>>,
}

impl State {
    /// Takes a subscription off, and tells the world to end it: one let go here only is served there for good (#8107).
    fn end(&mut self, n: u64) {
        if self.subs.remove(&n).is_some()
            && let Some(out) = &self.out
        {
            let _ = out.send(encode(&Value::Map([(1, Value::Uint(n))].into())).unwrap_or_default());
        }
    }
}

impl Views {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Subscribes for a socket: its number, and the queue its items arrive on. Kept and sent again whenever the world
    /// is reached; the queue closes when the socket is to be let go, and `behind`, if given, is notified then.
    pub fn subscribe(
        &self,
        request: Value,
        audiences: &[Id],
        behind: Option<Arc<Notify>>,
    ) -> (u64, Items) {
        self.subscribe_limited(
            request,
            audiences,
            None,
            behind,
            (crate::OUTBOUND, FRAME_MOST),
            A_SOCKET,
        )
    }

    /// An away Soul's kept-words capture. Its queue holds all the world sends in the longest wait for a proof (5 s of
    /// at most 8,000 bytes each, [`crate::inbox::Recipient::request`]). `since`: the world second from which the world
    /// sends again what was addressed to it, after a gap (#9515).
    pub(crate) fn subscribe_inbox(
        &self,
        request: Value,
        audiences: &[Id],
        since: Option<u64>,
    ) -> (u64, mpsc::Receiver<Vec<u8>>) {
        let queue = (CAPTURED, 16 * 1024);
        let (n, items) = self.subscribe_limited(request, audiences, since, None, queue, A_CAPTURE);
        (n, items.queue)
    }

    /// `queue`: how many items may wait on it, and its largest.
    fn subscribe_limited(
        &self,
        request: Value,
        audiences: &[Id],
        since: Option<u64>,
        behind: Option<Arc<Notify>>,
        queue: (usize, usize),
        whose: &'static str,
    ) -> (u64, Items) {
        let (capacity, most) = queue;
        let (tx, queue) = mpsc::channel(capacity);
        let waiting = Arc::new(AtomicUsize::new(0));
        let mut s = self.state();
        s.next += 1;
        let n = s.next;
        let mut frame = BTreeMap::from([
            (1, Value::Uint(n)),
            (2, request),
            (
                3,
                Value::Array(audiences.iter().map(|a| a.to_value()).collect()),
            ),
        ]);
        if let Some(second) = since {
            frame.insert(4, Value::Uint(second));
        }
        let frame = encode(&Value::Map(frame)).unwrap_or_default();
        if let Some(out) = &s.out {
            let _ = out.send(frame.clone());
        }
        let sub = (frame, tx, behind, most, whose, since, waiting.clone());
        s.subs.insert(n, sub);
        (n, Items::new(queue, waiting))
    }

    /// Ends a subscription.
    pub fn end(&self, n: u64) {
        self.state().end(n);
    }

    /// Lets every capture go, as a full queue does.
    #[cfg(test)]
    pub(crate) fn let_captures_go(&self) {
        let mut s = self.state();
        let captures: Vec<u64> = s
            .subs
            .iter()
            .filter(|(_, sub)| sub.4 == A_CAPTURE)
            .map(|(n, _)| *n)
            .collect();
        assert!(!captures.is_empty(), "a capture is subscribed");
        captures.into_iter().for_each(|n| s.end(n));
    }

    /// Subscriptions held now.
    pub fn held(&self) -> usize {
        self.state().subs.len()
    }

    fn connected(&self) -> mpsc::UnboundedReceiver<Vec<u8>> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut s = self.state();
        // Captures with no room for the word that the world was asked: each would take the world's next counts for all
        // it missed. They are let go, and subscribe again.
        let mut deaf = Vec::new();
        for (n, (frame, tx_sub, _, _, _, since, _)) in &s.subs {
            let again = since.and_then(|second| {
                // The capture is told that the world was asked, for the world's word that all of it was sent.
                let asked = encode(&Value::Map([(1, Value::Uint(12))].into())).ok()?;
                let asked = encode(&Value::Map([(ITEM, Value::Bytes(asked))].into())).ok()?;
                if tx_sub.try_send(asked).is_err() {
                    deaf.push(*n);
                }
                let Value::Map(mut m) = decode(frame).ok()?.value else {
                    return None;
                };
                m.insert(4, Value::Uint(second));
                encode(&Value::Map(m)).ok()
            });
            if deaf.last() != Some(n) {
                let _ = tx.send(again.unwrap_or_else(|| frame.clone()));
            }
        }
        for n in deaf {
            s.subs.remove(&n);
        }
        s.out = Some(tx);
        rx
    }

    fn disconnected(&self) {
        self.state().out = None;
    }

    /// A frame from the world, `{1: n, 2: item}` or `{1: n, 3: name}`, to its socket alone. Whose subscription it
    /// was when that queue is full: it is let go.
    fn route(&self, frame: &[u8]) -> Option<&'static str> {
        let Ok(Value::Map(mut m)) = decode(frame).map(|d| d.value) else {
            return None;
        };
        let Some(Value::Uint(n)) = m.remove(&1) else {
            return None;
        };
        let mut second = None;
        let to_client = match (m.remove(&2), m.remove(&3)) {
            (Some(item), _) => {
                if let Value::Bytes(b) = &item {
                    second = counted(b);
                }
                (ITEM, item)
            }
            (None, Some(name)) => (REFUSED, name),
            _ => return None,
        };
        let mut bytes = encode(&Value::Map([to_client].into())).unwrap_or_default();
        let mut s = self.state();
        let (_, tx, behind, most, whose, since, waiting) = s.subs.get_mut(&n)?;
        let whose = *whose;
        if whose == A_CAPTURE && second.is_some() {
            *since = second;
        }
        if bytes.len() > *most && whose == A_CAPTURE {
            // Let go for it, the capture would be sent it again and let go again: an empty item is its gap.
            bytes.clear();
        }
        if bytes.len() > *most {
            s.end(n);
            return Some(whose);
        }
        // A capture's reader takes from the queue itself, and joins nothing: its queue alone is its bound.
        let before = waiting.fetch_add(1, Ordering::Relaxed);
        let sent = if whose == A_CAPTURE || before < tx.max_capacity() || tx.is_closed() {
            tx.try_send(bytes)
        } else {
            Err(mpsc::error::TrySendError::Full(bytes))
        };
        match sent {
            Ok(()) => None,
            Err(mpsc::error::TrySendError::Closed(_)) => {
                s.end(n);
                None
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Dropping its queue's sender ends the socket's task; an agent's is told at once (#4979).
                if let Some(b) = behind {
                    b.notify_one();
                }
                s.end(n);
                Some(whose)
            }
        }
    }
}

/// Holds the views link to the world at `path` for as long as the gateway runs, reconnecting whenever it drops.
pub async fn run(gw: Arc<Gateway>, path: PathBuf) {
    loop {
        let Ok(stream) = UnixStream::connect(&path).await else {
            tokio::time::sleep(RETRY).await;
            continue;
        };
        let (mut read, mut write) = stream.into_split();
        let mut queue = gw.views.connected();
        let writer = tokio::spawn(async move {
            while let Some(frame) = queue.recv().await {
                let len = u32::try_from(frame.len()).unwrap_or(u32::MAX).to_be_bytes();
                if write.write_all(&len).await.is_err() || write.write_all(&frame).await.is_err() {
                    break;
                }
            }
        });
        loop {
            let mut len = [0u8; 4];
            if read.read_exact(&mut len).await.is_err() {
                break;
            }
            let len = u32::from_be_bytes(len) as usize;
            if len > FRAME_MOST {
                (gw.log)("a views frame from the world was too long; reconnecting");
                break;
            }
            let mut frame = vec![0u8; len];
            if read.read_exact(&mut frame).await.is_err() {
                break;
            }
            if let Some(whose) = gw.views.route(&frame) {
                (gw.log)(&format!("{whose}'s view queue was full; it was let go"));
            }
        }
        gw.views.disconnected();
        writer.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of the subscriptions the world was told to end, from the frames sent it so far.
    fn ended(sent: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<u64> {
        let mut ns = Vec::new();
        while let Ok(frame) = sent.try_recv() {
            let Ok(Value::Map(m)) = decode(&frame).map(|d| d.value) else {
                panic!("a frame to the world")
            };
            if let (Some(Value::Uint(n)), None) = (m.get(&1), m.get(&2)) {
                ns.push(*n);
            }
        }
        ns
    }

    fn item(n: u64, len: usize) -> Vec<u8> {
        encode(&Value::Map(
            [(1, Value::Uint(n)), (2, Value::Bytes(vec![0; len]))].into(),
        ))
        .unwrap()
    }

    #[test]
    fn i8107_a_subscription_the_gateway_lets_go_of_is_ended_at_the_world() {
        let views = Views::default();
        let mut sent = views.connected();
        // Its queue is full.
        let (full, _rx) = views.subscribe_inbox(Value::Uint(1), &[], None);
        for _ in 0..CAPTURED {
            assert_eq!(views.route(&item(full, 1)), None);
        }
        assert!(ended(&mut sent).is_empty(), "a queue with room is kept");
        assert_eq!(views.route(&item(full, 1)), Some(A_CAPTURE));
        assert_eq!(ended(&mut sent), [full]);
        // An item is too long for it.
        let (long, _rx) = views.subscribe(Value::Uint(1), &[], None);
        assert_eq!(views.route(&item(long, FRAME_MOST)), Some(A_SOCKET));
        assert_eq!(ended(&mut sent), [long]);
        // A capture is not let go for one: an empty item tells it of the gap.
        let (kept, mut rx) = views.subscribe_inbox(Value::Uint(1), &[], None);
        assert_eq!(views.route(&item(kept, 17 * 1024)), None);
        assert_eq!(rx.try_recv(), Ok(Vec::new()));
        assert!(ended(&mut sent).is_empty());
        views.end(kept);
        assert_eq!(ended(&mut sent), [kept]);
        // Its reader is gone.
        let (gone, rx) = views.subscribe_inbox(Value::Uint(1), &[], None);
        drop(rx);
        assert_eq!(views.route(&item(gone, 1)), None);
        assert_eq!(ended(&mut sent), [gone]);
        // Each is told once, though its owner ends it too.
        for n in [full, long, gone] {
            views.end(n);
        }
        assert!(ended(&mut sent).is_empty());
        assert_eq!(views.held(), 0);
    }

    /// #10045: what was taken from a socket's queue for a write not done yet has no other item in its place.
    #[test]
    fn i10045_no_more_waits_for_a_slow_socket_than_its_queue_holds() {
        let views = Views::default();
        let full = || {
            let (n, items) = views.subscribe(Value::Uint(1), &[], None);
            for _ in 0..crate::OUTBOUND {
                assert_eq!(views.route(&item(n, 1)), None);
            }
            (n, items)
        };
        // Ten are taken for a write the socket does not read: the next item finds no room.
        let (n, mut items) = full();
        (0..10).for_each(|_| assert!(items.join().is_some()));
        assert_eq!(views.route(&item(n, 1)), Some(A_SOCKET));
        // Once they are written there is room for ten more, and no more than ten.
        let (n, mut items) = full();
        (0..10).for_each(|_| assert!(items.join().is_some()));
        items.written();
        for _ in 0..10 {
            assert_eq!(views.route(&item(n, 1)), None);
        }
        assert_eq!(views.route(&item(n, 1)), Some(A_SOCKET));
    }

    #[test]
    fn i9515_a_capture_asks_again_from_its_last_second_when_the_world_is_back() {
        let views = Views::default();
        let mut sent = views.connected();
        let since = |frame: Vec<u8>| {
            let Ok(Value::Map(m)) = decode(&frame).map(|d| d.value) else {
                panic!("a frame to the world")
            };
            m.get(&4).cloned()
        };
        let (capture, _rx) = views.subscribe_inbox(Value::Uint(1), &[], None);
        assert_eq!(since(sent.try_recv().unwrap()), None, "nothing is owed yet");
        let counts = encode(&Value::Map(
            [
                (1, Value::Uint(4)),
                (3, Value::Uint(77)),
                (4, Value::Uint(2)),
            ]
            .into(),
        ))
        .unwrap();
        let routed = |n: u64| {
            let frame = [(1, Value::Uint(n)), (2, Value::Bytes(counts.clone()))];
            views.route(&encode(&Value::Map(frame.into())).unwrap())
        };
        assert_eq!(routed(capture), None);
        let mut sent = views.connected();
        assert_eq!(since(sent.try_recv().unwrap()), Some(Value::Uint(77)));
        views.end(capture);
        // One whose queue has no room for the word that the world was asked is let go: the next counts would otherwise
        // say that it missed nothing.
        let (full, mut rx) = views.subscribe_inbox(Value::Uint(1), &[], None);
        for _ in 0..CAPTURED {
            assert_eq!(routed(full), None);
        }
        let mut sent = views.connected();
        assert!(sent.try_recv().is_err(), "the world is not asked for it");
        assert_eq!(views.held(), 0);
        while rx.try_recv().is_ok() {}
        assert!(rx.is_closed(), "its owner is told, and subscribes again");
        // A socket's subscription is a live view: it is sent nothing again.
        let (socket, _rx) = views.subscribe(Value::Uint(1), &[], None);
        assert_eq!(routed(socket), None);
        let mut sent = views.connected();
        assert_eq!(since(sent.try_recv().unwrap()), None);
    }
}
