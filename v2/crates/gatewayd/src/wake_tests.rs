//! A sleeping world is asked for again until it is up (#9931).

use std::collections::BTreeMap;
use std::sync::Mutex;

use replica::encode::Value;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixListener;
use tokio::time::{Instant, sleep};

use super::*;
use crate::token::{Grant, Tokens};
use crate::world_link::Sent;
use crate::{Attached, Who, times};

fn soul() -> Grant {
    Grant::parse(&format!("soul-{}-1", "5a".repeat(16))).unwrap()
}

fn sign_in(gw: &Gateway) -> Attached {
    gw.attach(soul(), None, 1, Arc::new(Who::default()))
}

/// An agent's own question, as its client asks before its first act.
fn ask_something(gw: &Gateway, session: u64) {
    let ask = BTreeMap::from([(replica::sync::wire::IDS, Value::Array(vec![]))]);
    let sent = gw.link.ask(soul().key(), session, Value::Uint(1), ask);
    assert_eq!(sent, Sent::Restarting);
}

type Asked = Arc<Mutex<Vec<Instant>>>;

/// A gateway of a world that never comes up, asking a daemon that says `answer`, or nothing; and when it was asked.
fn asking(answer: Option<&'static str>) -> (Arc<Gateway>, Asked) {
    let gw = Gateway::new(Tokens::default(), vec![], Arc::new(|_| {}));
    let asked = Asked::default();
    let noted = asked.clone();
    gw.link
        .set_wake(Arc::new(move |heard: oneshot::Sender<String>| {
            noted.lock().unwrap().push(Instant::now());
            if let Some(answer) = answer {
                let _ = heard.send(answer.to_owned());
            }
        }));
    tokio::spawn(run(gw.clone()));
    (gw, asked)
}

fn times_asked(asked: &Asked) -> usize {
    asked.lock().unwrap().len()
}

/// A start that was made and lost: asked for again after half a minute, for as long as the agent is there; not once
/// more after it left; and at once when it is back.
#[tokio::test(start_paused = true)]
async fn an_answered_request_is_made_again_while_somebody_waits() {
    // `no not-asleep` too: a world said to be up, or stopped, may be asleep a little later.
    for answer in ["ok", "no not-asleep"] {
        let (gw, asked) = asking(Some(answer));
        let agent = sign_in(&gw);
        ask_something(&gw, agent.session);
        assert_eq!(times_asked(&asked), 1);
        sleep(Duration::from_secs(29)).await;
        assert_eq!(
            times_asked(&asked),
            1,
            "{answer}: not sooner than a start may take"
        );
        sleep(Duration::from_secs(17)).await;
        assert_eq!(times_asked(&asked), 2, "{answer}: asked again");
        sleep(Duration::from_secs(300)).await;
        let while_there = times_asked(&asked);
        assert!((8..=12).contains(&while_there), "{answer}: {while_there}");
        gw.detach(soul(), agent.session);
        drop(agent);
        sleep(Duration::from_secs(600)).await;
        assert_eq!(times_asked(&asked), while_there, "{answer}: nobody waits");
        let back = sign_in(&gw);
        ask_something(&gw, back.session);
        assert_eq!(times_asked(&asked), while_there + 1, "{answer}: at once");
        sleep(Duration::from_secs(46)).await;
        assert_eq!(times_asked(&asked), while_there + 2, "{answer}: and again");
    }
}

/// With no answer it is asked again within a second, in growing steps, and never more than about ten times a minute.
#[tokio::test(start_paused = true)]
async fn an_unanswered_request_is_made_again_soon_in_growing_steps() {
    let (gw, asked) = asking(None);
    let agent = sign_in(&gw);
    ask_something(&gw, agent.session);
    sleep(Duration::from_millis(1200)).await;
    let soon = times_asked(&asked);
    assert!((3..=4).contains(&soon), "{soon}");
    sleep(Duration::from_secs(60)).await;
    let later = times_asked(&asked);
    assert!((7..=9).contains(&later), "{later}");
}

/// Nobody asked anything: nothing is asked for, so a world only watched sleeps on.
#[tokio::test(start_paused = true)]
async fn nothing_is_asked_for_with_nobody_waiting() {
    let (gw, asked) = asking(None);
    let _agent = sign_in(&gw);
    sleep(Duration::from_secs(600)).await;
    assert_eq!(times_asked(&asked), 0);
}

/// The gateways of one machine that ask in the same moment, with the daemon away, do not ask in one moment again.
#[tokio::test(start_paused = true)]
async fn gateways_that_asked_at_once_do_not_ask_at_once_again() {
    const GATEWAYS: usize = 64;
    let mut all = Vec::new();
    for _ in 0..GATEWAYS {
        let (gw, asked) = asking(None);
        let agent = sign_in(&gw);
        ask_something(&gw, agent.session);
        all.push((gw, asked, agent));
    }
    sleep(Duration::from_secs(40)).await;
    // How many made their `n`th request within the busiest 10 ms.
    let crowd = |n: usize| {
        let mut at: Vec<Instant> = all.iter().map(|(_, a, _)| a.lock().unwrap()[n]).collect();
        at.sort();
        at.iter()
            .map(|t| {
                at.iter()
                    .filter(|o| **o >= *t && **o < *t + Duration::from_millis(10))
                    .count()
            })
            .max()
            .unwrap()
    };
    let crowds: Vec<usize> = (0..5).map(crowd).collect();
    println!("requests within the busiest 10 ms, by round: {crowds:?}");
    assert_eq!(crowds[0], GATEWAYS, "all at once at first");
    assert!(crowds[1] <= GATEWAYS / 3, "{crowds:?}");
    assert!(crowds[2..].iter().all(|c| *c <= GATEWAYS / 5), "{crowds:?}");
}

/// The daemon away for a moment, by its real socket: an act waiting for the world has it asked for as soon as the
/// daemon is back. A connection closed with no answer counts as none.
#[tokio::test]
async fn a_daemon_away_for_a_moment_is_asked_once_it_is_back() {
    let path = std::env::temp_dir().join(format!("gw-wake-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let gw = Gateway::new(Tokens::default(), vec![], Arc::new(|_| {}));
    gw.link.set_wake(by_daemon(path.clone(), "a-world".into()));
    tokio::spawn(run(gw.clone()));
    let Grant::Actor(actor) = soul();
    let (key, now) = (soul().key(), times::stamp());
    let sent = gw.link.submit(key, actor, 1, vec![1], now, 60_000_000);
    assert_eq!(sent, Sent::Sent, "held");
    sleep(Duration::from_secs(1)).await;
    let daemon = UnixListener::bind(&path).unwrap();
    let line = |stream: UnixStream| async move {
        let mut stream = BufReader::new(stream);
        let mut line = String::new();
        stream.read_line(&mut line).await.unwrap();
        (line, stream)
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        // Over the daemon's connections: closed, nothing said.
        let (first, closed) = line(daemon.accept().await.unwrap().0).await;
        drop(closed);
        let (second, mut answered) = line(daemon.accept().await.unwrap().0).await;
        answered.write_all(b"ok\n").await.unwrap();
        assert_eq!([first, second], ["wake a-world\n", "wake a-world\n"]);
    })
    .await
    .expect("asked again soon after the daemon is back");
    // Heard: not asked again for half a minute.
    let more = tokio::time::timeout(Duration::from_secs(3), daemon.accept()).await;
    assert!(more.is_err(), "asked again though it was answered");
    let _ = std::fs::remove_file(&path);
}
