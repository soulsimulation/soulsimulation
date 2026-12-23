//! One world's gateway with an agent signed in and its act waiting for the world, for
//! `supervisor/runs/sleep-and-wake.sh away` (#9931): the gateway's own link and its own requests to the machine's alarm
//! daemon, no port opened. It ends after the seconds given.
//!
//!     held_act <alarms.sock> <world> <seconds>

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gatewayd::receipts::Who;
use gatewayd::token::{Grant, Tokens};
use gatewayd::{Gateway, times, wake, world_link};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, socket, world, seconds] = &args[..] else {
        panic!("held_act <alarms.sock> <world> <seconds>");
    };
    let within: u32 = seconds.parse().expect("seconds");
    let gw = Gateway::new(Tokens::default(), vec![], Arc::new(|l| println!("{l}")));
    gw.link
        .set_wake(wake::by_daemon(PathBuf::from(socket), world.clone()));
    // The stand-in world has no socket for a gateway: for this one it stays away.
    let nowhere = PathBuf::from(socket).with_extension("no-world");
    tokio::spawn(world_link::run(gw.clone(), nowhere));
    let soul = Grant::parse(&format!("soul-{}-1", "5a".repeat(16))).expect("a grant");
    let Grant::Actor(actor) = soul;
    let _agent = gw.attach(soul, None, 1, Arc::new(Who::default()));
    let left = i64::from(within) * 1_000_000;
    let sent = gw
        .link
        .submit(soul.key(), actor, 1, vec![1], times::stamp(), left);
    println!("{world}: an act waits: {sent:?}");
    tokio::time::sleep(Duration::from_secs(within.into())).await;
}
