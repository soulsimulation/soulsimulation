//! What a word of the world reaches (#9552): the views of the Souls that follow their own bodies, as the gateway
//! subscribes them, the log and the public stream.
use super::closed_public::{Seen, entry_of, has, streamed, watch};
use super::*;

/// One event as a place has it: when, its fields, and the whole entry that carries it.
#[derive(Clone, Debug)]
pub(super) struct Heard {
    pub(super) at: i64,
    pub(super) fields: BTreeMap<u64, Value>,
    /// Who its entry says acted.
    pub(super) actor: Actor,
    entry: Vec<u8>,
}

impl Heard {
    /// Whether its entry holds one of `ids`, in any field of it.
    pub(super) fn names(&self, ids: &[Id]) -> bool {
        ids.iter().any(|id| has(&self.entry, *id))
    }
}

/// Each event `name` in `entries` (each its world time and its bytes).
fn events(entries: &[(i64, Vec<u8>)], name: &str) -> Vec<Heard> {
    let mut out = Vec::new();
    for (at, entry) in entries {
        let e = entry_of(&decode(entry).unwrap().value);
        for (e, ev) in e
            .iter()
            .flat_map(|e| e.events.iter().flatten().map(move |v| (e, v)))
        {
            if ev.name.as_str() == name {
                out.push(Heard {
                    at: *at,
                    fields: ev.fields.clone(),
                    actor: e.envelope.actor,
                    entry: entry.clone(),
                });
            }
        }
    }
    out
}

/// Each event `name` in the world's log.
pub(super) fn in_log(w: &Seeded, name: &str) -> Vec<Heard> {
    let entries: Vec<_> = logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .map(|e| (e.envelope.at, encode(&e.to_value()).unwrap()))
        .collect();
    events(&entries, name)
}

/// Each event `name` in the world's public stream, once it shows the world past `t`.
pub(super) fn in_public(w: &Seeded, t: i64, name: &str) -> Vec<Heard> {
    events(&streamed(w, t), name)
}

/// The views of some of a served world's Souls, each following its own body.
pub(super) struct Views(Vec<Seen>);

impl Views {
    pub(super) fn of(w: &Seeded, socket: &Path, souls: &[usize]) -> Views {
        let one = |k: &usize| watch(socket, w.souls[*k], body_of(w, w.souls[*k]));
        Views(souls.iter().map(one).collect())
    }

    /// Each view's events `name`, once each view was sent something from after `past`: a view is sent the log in its
    /// order, so an earlier entry it has not got by then it never gets. Somebody near them all moves after `past`.
    pub(super) fn heard(&self, past: i64, name: &str) -> Vec<Vec<Heard>> {
        let end = Instant::now() + Duration::from_secs(30);
        let one = |(k, seen): (usize, &Seen)| loop {
            let got = seen.lock().unwrap().clone();
            if got.iter().any(|(at, _)| *at > past) {
                return events(&got, name);
            }
            assert!(Instant::now() < end, "view {k} is told on past {past}");
            std::thread::sleep(Duration::from_millis(50));
        };
        self.0.iter().enumerate().map(one).collect()
    }
}
