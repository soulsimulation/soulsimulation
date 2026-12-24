//! The alarm record (Engine v2 O2, #2731): each sleeping world's next due change, in the directory, so a sleep
//! survives a supervisor restart and a reboot.
//!
//! One object per machine, `alarms/<machine>`, a line per world: `<world> <due µs from the Unix epoch>`, or
//! `<world> none` for a world asleep with nothing due (it wakes only for an intent). The machine's alarm daemon
//! ([`crate::wake`]) is its one writer: a world asks the daemon to set its alarm and sleeps only once the write is
//! acknowledged. Each write is conditional on the version last read (the store's `If-Match`), so a second writer
//! is refused by name, never silently lost.
//!
//! A damaged line costs only itself (#9931): the daemon that reads it starts with every other world's alarm. A line that
//! still names its world says that world is asleep, only not until when, so it is due now: the world is started, sees
//! its own next change and sleeps again. One that names no world is left out. Both are told ([`Record::unread`]). A record
//! that holds something and gives no world at all is refused: the daemon ends, and its service is told as down.
//!
//! A line is the daemon's knowledge that the world is asleep (#6377): it is set by the world's acknowledged alarm and
//! removed ([`Record::forget`]) when the world says `awake` or an operator says `stopped`. A removal is written with
//! the record's next write, or by [`Record::flush`] at the daemon's next idle second, so a crowd waking costs one
//! write, not one per world.

use std::collections::BTreeMap;

use directoryd::directory::store::{Store, When};

use crate::World;

/// Each world's alarm: its next due time (µs from the Unix epoch), or `None` for nothing due.
pub type Alarms = BTreeMap<String, Option<i64>>;

/// The record's key for `machine`.
pub fn key(machine: &str) -> String {
    format!("alarms/{machine}")
}

/// Reads a record's bytes: the alarms, and what was wrong with each damaged line.
pub fn read(bytes: &[u8]) -> (Alarms, Vec<String>) {
    let mut out = Alarms::new();
    let mut unread = Vec::new();
    for line in bytes
        .split(|b| *b == b'\n')
        .filter(|l| !l.trim_ascii().is_empty())
    {
        let line = String::from_utf8_lossy(line);
        let (world, due) = line.split_once(' ').unwrap_or((&*line, ""));
        let due = match due {
            "none" => Some(None),
            d => d.parse().ok().map(Some),
        };
        let named = world
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if let Some(due) = due.filter(|_| named) {
            out.insert(world.to_owned(), due);
        } else if World::parse(world).is_ok_and(|w| w.name() == world) {
            // Never over a whole line of the same world.
            out.entry(world.to_owned()).or_insert(Some(0));
            unread.push(format!("{line:?}: no due time: started now"));
        } else {
            unread.push(format!("{line:?}: no world's: left out"));
        }
    }
    (out, unread)
}

/// A record's bytes.
pub fn write(alarms: &Alarms) -> Vec<u8> {
    let mut out = String::new();
    for (world, due) in alarms {
        match due {
            Some(d) => out.push_str(&format!("{world} {d}\n")),
            None => out.push_str(&format!("{world} none\n")),
        }
    }
    out.into_bytes()
}

/// A machine's alarm record as last read or written, with the version a write is conditional on.
pub struct Record<S: Store> {
    store: S,
    key: String,
    etag: Option<String>,
    pub alarms: Alarms,
    /// What was wrong with each damaged line when it was loaded (#9931); the next write leaves them out.
    pub unread: Vec<String>,
    /// Lines removed in memory and not yet written.
    changed: bool,
}

impl<S: Store> Record<S> {
    /// Reads `machine`'s record; none yet is an empty one.
    pub fn load(store: S, machine: &str) -> Result<Record<S>, String> {
        let key = key(machine);
        let (etag, (alarms, unread)) = match store
            .get(&key)
            .map_err(|r| format!("{}: {}", r.name, r.detail))?
        {
            Some(o) => (Some(o.etag), read(&o.bytes)),
            None => (None, (Alarms::new(), Vec::new())),
        };
        if alarms.is_empty() && !unread.is_empty() {
            return Err(format!(
                "alarms: no line can be read: {}",
                unread.join("; ")
            ));
        }
        Ok(Record {
            store,
            key,
            etag,
            alarms,
            unread,
            changed: false,
        })
    }

    /// Sets `world`'s alarm and writes the record. Not written is not set: the world stays awake.
    pub fn set(&mut self, world: &str, due: Option<i64>) -> Result<(), String> {
        let mut next = self.alarms.clone();
        next.insert(world.to_owned(), due);
        self.put(&next)?;
        self.alarms = next;
        Ok(())
    }

    /// Removes `world`'s line: in memory at once, written with the next write ([`Record::set`] or
    /// [`Record::flush`]). Whether it had one.
    pub fn forget(&mut self, world: &str) -> bool {
        let had = self.alarms.remove(world).is_some();
        self.changed |= had;
        had
    }

    /// Writes the record when a line was removed since the last write. A write that fails leaves the mark, so the
    /// next flush tries again.
    pub fn flush(&mut self) -> Result<(), String> {
        if !self.changed {
            return Ok(());
        }
        let now = self.alarms.clone();
        self.put(&now)
    }

    /// Writes `alarms` conditional on the version last read or written; clears the mark once written.
    fn put(&mut self, alarms: &Alarms) -> Result<(), String> {
        let when = match &self.etag {
            Some(e) => When::Is(e),
            None => When::Absent,
        };
        let etag = self
            .store
            .put(&self.key, &write(alarms), when)
            .map_err(|r| format!("{}: {}", r.name, r.detail))?;
        self.etag = Some(etag);
        self.changed = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directoryd::directory::store::Memory;

    #[test]
    fn a_record_reads_back_and_survives_a_new_reader() {
        let store = Memory::default();
        let mut r = Record::load(&store, "m").expect("loaded");
        r.set("a", Some(5_000_000)).expect("set");
        r.set("b", None).expect("set");
        r.set("a", Some(7_000_000)).expect("set again");
        // A restarted daemon reads what was written.
        let again = Record::load(&store, "m").expect("loaded");
        assert_eq!(
            again.alarms,
            Alarms::from([("a".into(), Some(7_000_000)), ("b".into(), None)])
        );
    }

    /// #9931: a damaged line keeps no other world's alarm from being read.
    #[test]
    fn a_damaged_line_costs_only_itself() {
        let world = |n: u8| format!("{n:032x}-{:032x}-0", 1);
        let (a, b, c, d) = (world(1), world(2), world(3), world(4));
        let whole = format!("{a} 5000000\n{b} none\n{c} 7000000\n{d} 9000000\n");
        let (all, unread) = read(whole.as_bytes());
        assert_eq!((all.len(), unread.len()), (4, 0));
        // Not a due time, or bytes that are no text: that world is asleep all the same, and due now.
        for damage in [&b"5x"[..], b"", b"\xff\xfe", b"99999999999999999999999"] {
            let mut bytes = format!("{a} ").into_bytes();
            bytes.extend_from_slice(damage);
            bytes.extend_from_slice(&whole.as_bytes()[a.len() + 8..]);
            let (alarms, unread) = read(&bytes);
            let mut want = all.clone();
            want.insert(a.clone(), Some(0));
            assert_eq!(alarms, want, "{damage:?}");
            assert_eq!(unread.len(), 1, "{unread:?}");
        }
        // Cut within a name: that line is no world's. Every line before it stands.
        let cut = whole.len() - d.len();
        let (alarms, unread) = read(&whole.as_bytes()[..cut]);
        assert_eq!(alarms.keys().collect::<Vec<_>>(), [&a, &b, &c]);
        assert_eq!(unread.len(), 1, "{unread:?}");
        // Damaged at any one place, the other three are there.
        for at in 0..whole.len() {
            let mut bytes = whole.clone().into_bytes();
            bytes[at] = 0xff;
            let line = whole[..at].matches('\n').count();
            let (alarms, _) = read(&bytes);
            for (k, world) in [&a, &b, &c, &d].into_iter().enumerate() {
                // A lost line end joins two lines: the second goes with it.
                if k != line && !(k == line + 1 && whole.as_bytes()[at] == b'\n') {
                    assert_eq!(alarms.get(world), all.get(world), "byte {at}, line {k}");
                }
            }
        }
    }

    /// #9931: a daemon starts on a record with a damaged line, tells it, and the next write leaves a whole record.
    #[test]
    fn a_record_with_a_damaged_line_is_loaded_and_written_whole_again() {
        let store = Memory::default();
        let bytes = b"rubbish\nb 7\n";
        store.put(&key("m"), bytes, When::Absent).expect("put");
        let mut r = Record::load(&store, "m").expect("loaded");
        assert_eq!(r.alarms, Alarms::from([("b".into(), Some(7))]));
        assert_eq!(r.unread.len(), 1);
        r.set("c", None).expect("set");
        let again = Record::load(&store, "m").expect("loaded");
        assert_eq!((again.alarms.len(), again.unread.len()), (2, 0));
        // Nothing of it can be read: not a machine with no world asleep.
        let store = Memory::default();
        store
            .put(&key("m"), b"rubbish\n\xff\n", When::Absent)
            .expect("put");
        let refused = Record::load(&store, "m").err().expect("refused");
        assert!(refused.contains("no line can be read"), "{refused}");
        // An empty record is one: every world is up.
        let store = Memory::default();
        store.put(&key("m"), b"", When::Absent).expect("put");
        assert!(Record::load(&store, "m").expect("loaded").alarms.is_empty());
    }

    #[test]
    fn a_second_writer_is_refused_not_lost() {
        let store = Memory::default();
        let mut one = Record::load(&store, "m").expect("loaded");
        let mut two = Record::load(&store, "m").expect("loaded");
        one.set("a", Some(1)).expect("first");
        assert!(
            two.set("b", Some(2))
                .unwrap_err()
                .starts_with("precondition-failed")
        );
        let store_alarms = Record::load(&store, "m").expect("loaded").alarms;
        assert_eq!(store_alarms, Alarms::from([("a".into(), Some(1))]));
    }

    #[test]
    fn an_unreachable_store_sets_nothing() {
        let store = Memory::default();
        let mut r = Record::load(&store, "m").expect("loaded");
        store.set_reachable(false);
        assert!(r.set("a", Some(1)).is_err());
        assert!(r.alarms.is_empty());
    }

    #[test]
    fn a_forgotten_line_is_written_at_the_next_flush_and_a_failed_one_is_tried_again() {
        let store = Memory::default();
        let mut r = Record::load(&store, "m").expect("loaded");
        r.set("a", Some(1)).expect("set");
        r.set("b", None).expect("set");
        assert!(r.forget("a"));
        assert!(!r.forget("gone"), "no line, nothing to forget");
        // In memory at once; not yet written.
        assert_eq!(r.alarms, Alarms::from([("b".into(), None)]));
        assert_eq!(Record::load(&store, "m").expect("loaded").alarms.len(), 2);
        store.set_reachable(false);
        assert!(r.flush().is_err());
        store.set_reachable(true);
        r.flush().expect("tried again");
        assert_eq!(
            Record::load(&store, "m").expect("loaded").alarms,
            Alarms::from([("b".into(), None)])
        );
    }

    #[test]
    fn a_set_writes_a_forgotten_line_too() {
        let store = Memory::default();
        let mut r = Record::load(&store, "m").expect("loaded");
        r.set("a", Some(1)).expect("set");
        r.forget("a");
        r.set("b", Some(2)).expect("set");
        assert_eq!(
            Record::load(&store, "m").expect("loaded").alarms,
            Alarms::from([("b".into(), Some(2))])
        );
    }
}
