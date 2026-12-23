set -uo pipefail
cat > v2/crates/worldd/tests/catch_up.rs <<'BENCH'
//! #9515, a measure: what it costs a world when hundreds of away Souls catch up at once, as they do when their gateway
//! comes back. Each capture subscribes anew and asks from a second; the view tier reads every utterance it still has for
//! each, on the thread that feeds every viewer, so this is how long that thread serves nobody else.
//! Run: `cargo test --release -p worldd --test catch_up -- --ignored --nocapture`.

// A measure reads the real clock.
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use replica::effects::{Actor, Body, Cause, Effect, Envelope, Part, Rest};
use replica::encode::{Value, encode};
use replica::ids::{Hash, Id, Minter, Purpose, Scope as IdScope};
use replica::speech::Said;
use replica::views::Level;
use replica::world_model::Audience;
use sim::text::Store;
use worldd::views::subscription::{Hub, Request, Scope};

/// As many utterances as the view tier has to send again, and how long each is.
const SAID: u64 = 2_048;
const BYTES: usize = 200;
const SOULS: [u64; 4] = [20, 100, 300, 1_000];

fn id(n: u64) -> Id {
    Id::new(IdScope([0x95; 16]), n).expect("an id")
}
fn body(soul: u64) -> Id {
    id(10 + soul)
}

/// [`SAID`] lines kept in `text`: their references.
fn lines(text: &Store) -> Vec<Id> {
    let line = |n: u64| format!("{n:0>BYTES$}");
    (0..SAID)
        .map(|n| {
            text.write(line(n).as_bytes(), Audience::Everyone, id(1))
                .expect("kept")
        })
        .collect()
}

/// A hub that has read an utterance of each of `lines`, four a second, each heard by `hearers` of `souls` in turn.
fn hub(text: &Arc<Store>, lines: &[Id], souls: u64, hearers: u64) -> Hub {
    let mut hub = Hub::with_words(Arc::clone(text));
    for (n, words) in (0..).zip(lines) {
        let said = Said {
            words: *words,
            reach_mm: 8_000,
            audience: Audience::Everyone,
            hearers: (0..hearers)
                .map(|k| body((n * hearers + k) % souls))
                .collect(),
            length: 500_000,
        };
        let e = Effect {
            envelope: Envelope {
                sequence: n + 1,
                at: 1_000_000 + i64::try_from(n).unwrap() * 250_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: id(1),
            },
            body: Body::Changes(Vec::new()),
            events: Some(vec![said.event()]),
            rest: Rest::new(),
        };
        let part = Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"9515-catch-up").to_bytes()),
            ),
            (2, Value::Array(vec![e.to_value()])),
        ]));
        hub.tick(&Part::read(&encode(&part).expect("bytes")).expect("a part"))
            .expect("a tick");
    }
    hub
}

#[test]
#[ignore = "a measure: release build"]
fn i9515_hundreds_of_away_souls_catch_up_at_once() {
    let folder = std::env::temp_dir().join(format!("souls-9515-catch-up-{}", std::process::id()));
    let scope = IdScope([0x95; 16]);
    // As a served world keeps its words, and with no file under it.
    let disk = Store::open_dir(&folder, Minter::new(worldd::words::scope(scope))).expect("a store");
    let memory = worldd::words::in_memory(scope).expect("a store");
    for (store, text) in [("on disk", disk), ("in memory", memory)] {
        let text = Arc::new(text);
        let lines = lines(&text);
        for souls in SOULS {
            for hearers in [1, 10] {
                let mut hub = hub(&text, &lines, souls, hearers);
                for (what, since) in [("all of it", 0), ("nothing new", 1 + (SAID as i64 - 1) / 4)] {
                    let mut took: Vec<(u128, usize, usize)> = (0..5)
                        .map(|_| {
                            let (mut items, mut bytes) = (0, 0);
                            let from = Instant::now();
                            for soul in 0..souls {
                                let r = Request {
                                    scopes: vec![Scope::Follow(body(soul))],
                                    level: Level::Counts,
                                    budget: 8_000,
                                };
                                let sub = hub
                                    .subscribe_as(r, BTreeSet::from([body(soul)]))
                                    .expect("a subscription");
                                hub.again(sub, since).expect("sent again");
                                for o in hub.drain(sub) {
                                    items += 1;
                                    bytes += o.bytes.len();
                                }
                                hub.unsubscribe(sub);
                            }
                            (from.elapsed().as_micros(), items, bytes)
                        })
                        .collect();
                    took.sort_unstable();
                    let (us, items, bytes) = took[2];
                    println!(
                        "{store}: {souls:>5} Souls, each line heard by {hearers:>2}, asking for {what}: {:>8.2} ms (worst {:.2}), {items} items, {bytes} bytes",
                        us as f64 / 1_000.0,
                        took[4].0 as f64 / 1_000.0,
                    );
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}
BENCH
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
nproc; grep -m1 "model name" /proc/cpuinfo
cargo fmt --check -p worldd 2>&1 | head -60
for n in 1 2; do
  cargo test --release -p worldd --locked --test catch_up -- --ignored --nocapture 2>&1 | grep -vE "$q" | cut -c1-300 | tail -60
  echo "bench exit ${PIPESTATUS[0]}"
done
exit 0
