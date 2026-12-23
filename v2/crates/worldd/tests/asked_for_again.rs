//! #9931: gateways ask the machine's real alarm daemon for sleeping worlds, over its socket, while it is away for a
//! moment. A world asleep is started once it is back; a world stopped on purpose is asked for too and never started.

use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use directoryd::directory::store::Memory;
use gatewayd::Gateway;
use gatewayd::token::{Grant, Tokens};
use supervisor::alarm::Record;
use supervisor::wake::{Daemon, Waker, listen};
use tokio::sync::oneshot;

/// The worlds the daemon started.
struct Started(Arc<Mutex<Vec<String>>>);

impl Waker for Started {
    fn wake(&mut self, worlds: &[String]) {
        self.0.lock().unwrap().extend_from_slice(worlds);
    }
}

type Answers = Arc<Mutex<Vec<String>>>;

/// A gateway of `world` holding an act for it, and what the daemon answered it.
fn gateway_with_an_act(socket: &std::path::Path, world: &str) -> (Arc<Gateway>, Answers) {
    let gw = Gateway::new(Tokens::default(), vec![], Arc::new(|_| {}));
    let ask = gatewayd::wake::by_daemon(socket.to_owned(), world.to_owned());
    let answers = Answers::default();
    let heard = answers.clone();
    gw.link
        .set_wake(Arc::new(move |to: oneshot::Sender<String>| {
            let (tell, answer) = oneshot::channel();
            ask(tell);
            let heard = heard.clone();
            tokio::spawn(async move {
                if let Ok(answer) = answer.await {
                    heard.lock().unwrap().push(answer.clone());
                    let _ = to.send(answer);
                }
            });
        }));
    tokio::spawn(gatewayd::wake::run(gw.clone()));
    let soul = Grant::parse(&format!("soul-{}-1", "5a".repeat(16))).unwrap();
    let Grant::Actor(actor) = soul;
    let now = gatewayd::times::stamp();
    let sent = gw
        .link
        .submit(soul.key(), actor, 1, vec![1], now, 60_000_000);
    assert_eq!(sent, gatewayd::world_link::Sent::Sent, "held");
    (gw, answers)
}

#[tokio::test]
async fn a_world_asleep_is_started_once_the_daemon_is_back_and_a_stopped_one_never() {
    let root = std::env::temp_dir().join(format!("asked-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = |n: u8| format!("{n:032x}-{:032x}-0", 1);
    let (asleep, stopped) = (world(1), world(2));
    for w in [&asleep, &stopped] {
        std::fs::create_dir_all(root.join("worlds").join(w)).unwrap();
    }
    let socket = root.join("alarms.sock");
    // The daemon is away: both are asked for, and nobody hears.
    let a = gateway_with_an_act(&socket, &asleep);
    let b = gateway_with_an_act(&socket, &stopped);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let answers = |g: &(Arc<Gateway>, Answers)| g.1.lock().unwrap().clone();
    assert!(answers(&a).is_empty() && answers(&b).is_empty());
    // It is back, with its record: one of them is asleep. The other was stopped, so it has no line (#6377).
    let started = Arc::new(Mutex::new(Vec::new()));
    let (to, from) = mpsc::channel();
    listen(&socket, &root, to).unwrap();
    let (mut waker, line) = (Started(started.clone()), asleep.clone());
    std::thread::spawn(move || {
        let mut record = Record::load(Memory::default(), "m").unwrap();
        record.set(&line, None).unwrap();
        Daemon::new(record).run(&from, &mut waker, || 0);
    });
    tokio::time::timeout(Duration::from_secs(10), async {
        while answers(&a).is_empty() || answers(&b).is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("both asked again and were answered");
    assert_eq!(answers(&a), ["ok"]);
    assert_eq!(answers(&b), ["no not-asleep"]);
    assert_eq!(*started.lock().unwrap(), [asleep], "the stopped one is not");
    let _ = std::fs::remove_dir_all(&root);
}
