//! Whether a state field a library's entry no longer has may go from a world's own entry of the kind (#7412), read from
//! the world itself.
//!
//! An entry declares a state field and its default; a thing carries the field only once something wrote it: a form, a
//! maker, an edit, or the seed. So a field that is gone holds the change only when
//!
//! - not everyone may see it (`open`): what says who may goes with the field, and a value may be written until the
//!   restart that reads the new entry; or
//! - the kind has roles: its open activity goes on over the restart, by the new entry's forms, from what the old one's
//!   left in it; or
//! - a thing of the kind carries it ([`Things`]). The value is never taken from the thing; or
//! - an entry the world keeps may read it ([`reads`]): the world's own, one held itself, or a creator's.
//!
//! What is read is every node of the world, whatever it is in: its newest checkpoint, then the log's whole records after
//! it, up to when the plan is made. That is the things on the ground, in hands, in slots, in closed containers and on
//! their way to another zone. A removed thing is in neither, and the edits that could bring one back are in memory only,
//! so none outlives the restart that reads the new entries. A stock's things not yet taken are made from the entries. A
//! template's worlds have folders of their own.
//!
//! What a thing is given between the plan and that restart stays on it, read by nothing. A later entry that gives its
//! number to a new field is held for it (`entries.state-number-held`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use replica::effects::{LinkState, NodeState};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::defined;
use replica::rules::json::{self, Value as Json};
use replica::world_model::plain;
use supervisor::deploy::write_whole;

use crate::serve;

/// The world's things, as far as the entries go.
#[derive(Default)]
pub(crate) struct Things {
    /// How many nodes carry each field, by the kind (and the entry) they are of.
    carry: BTreeMap<String, BTreeMap<u64, usize>>,
    /// How many links of each type are at them, by the same kinds.
    linked: BTreeMap<String, BTreeMap<String, usize>>,
    /// How many nodes are in each of their slots, by the same kinds and the slot's number.
    filled: BTreeMap<String, BTreeMap<u64, usize>>,
    /// Each creator's kind defined in the world, and its record.
    made: Vec<(String, Json)>,
}

impl Things {
    /// Those of the world at `dir`, which may be running: its folder is only read.
    pub fn read(dir: &Path) -> Result<Things, String> {
        // Read again once: a running world may put a new checkpoint or a shorter log in place between the two reads.
        let world = serve::on_disk(dir).or_else(|_| serve::on_disk(dir))?;
        let state = world.tree().to_state();
        let mut out = Things::default();
        out.add_all(&state.nodes, state.links.values());
        for f in state.in_flight.values() {
            out.add_all(&f.nodes, f.links.values());
        }
        for (_, full, bytes) in defined::nodes(world.tree()) {
            if let Some(d) = defined::stored(&full, &bytes) {
                out.made.push((plain(&full).to_owned(), d.entry.clone()));
            }
        }
        Ok(out)
    }

    /// Some of the world's nodes and their links: what each carries, the links at it and what is in its slots.
    pub fn add_all<'a>(
        &mut self,
        nodes: &BTreeMap<Id, NodeState>,
        links: impl Iterator<Item = &'a LinkState>,
    ) {
        let names = |n: &NodeState| Self::names(n.kind.as_str(), &n.fields);
        for n in nodes.values() {
            self.add(n.kind.as_str(), &n.fields);
            if let (Some(on), Some(slot)) = (n.parent.and_then(|p| nodes.get(&p)), n.slot) {
                for name in names(on) {
                    *self
                        .filled
                        .entry(name)
                        .or_default()
                        .entry(slot)
                        .or_default() += 1;
                }
            }
        }
        for l in links {
            // Once for a kind, also where both its ends are of it.
            let at = l.ends.iter().filter_map(|e| nodes.get(e)).flat_map(names);
            for name in at.collect::<BTreeSet<_>>() {
                let ty = l.ty.as_str().to_owned();
                *self.linked.entry(name).or_default().entry(ty).or_default() += 1;
            }
        }
    }

    /// The kinds a node counts for: its own, or the thing's an activity's kind is named after, and the entry it borrows.
    fn names(kind: &str, fields: &BTreeMap<u64, Value>) -> BTreeSet<String> {
        let of = |k: &str| {
            let k = plain(k);
            k.strip_suffix("_activity").unwrap_or(k).to_owned()
        };
        let mut names = BTreeSet::from([of(kind)]);
        if let Some(Value::Text(entry)) = fields.get(&import_eden::F_ENTRY) {
            names.insert(of(entry.as_str()));
        }
        names
    }

    /// One node and the fields it carries.
    pub fn add(&mut self, kind: &str, fields: &BTreeMap<u64, Value>) {
        for name in Self::names(kind, fields) {
            let carry = self.carry.entry(name).or_default();
            for n in fields.keys() {
                *carry.entry(*n).or_default() += 1;
            }
        }
    }

    /// How many things of `kind` carry field `n`.
    pub fn carrying(&self, kind: &str, n: u64) -> usize {
        let of = self.carry.get(kind).and_then(|c| c.get(&n));
        of.copied().unwrap_or(0)
    }

    /// How many links of the tree's type `ty` are at things of `kind`.
    pub fn linked(&self, kind: &str, ty: &str) -> usize {
        let of = self.linked.get(kind).and_then(|c| c.get(ty));
        of.copied().unwrap_or(0)
    }

    /// How many nodes are in slot number `slot` of things of `kind`.
    pub fn filling(&self, kind: &str, slot: u64) -> usize {
        let of = self.filled.get(kind).and_then(|c| c.get(&slot));
        of.copied().unwrap_or(0)
    }

    /// The creators' kinds, by plain name, and their records.
    pub fn made(&self) -> &[(String, Json)] {
        &self.made
    }
}

/// Whether everyone may see state field `field` of `entry`: its own audience says so, and the entry's `closed` section
/// does not name it.
pub(crate) fn open(entry: &Json, field: &str, was: &Json) -> bool {
    let rule = was.get("audience").and_then(|a| a.get("rule"));
    let shut = entry.get("closed").and_then(|c| c.get("fields"));
    let mut shut = shut.and_then(Json::arr).unwrap_or(&[]).iter();
    rule.and_then(Json::str) == Some("everyone") && !shut.any(|f| f.str() == Some(field))
}

/// Whether `entry` may read field `field` of a thing of another kind: it says the name anywhere but where it declares a
/// state field of its own, or a form of it runs code (`hatch`), which reads what no walk of the entry shows. Wide on
/// purpose: an entry that only shares the word holds the field too.
pub(crate) fn reads(entry: &Json, field: &str) -> bool {
    fn says(v: &Json, word: &str) -> bool {
        match v {
            Json::Obj(o) => o.iter().any(|(k, v)| k == word || says(v, word)),
            Json::Arr(a) => a.iter().any(|v| says(v, word)),
            v => v.str() == Some(word),
        }
    }
    fn code(v: &Json) -> bool {
        match v {
            Json::Obj(o) => o.iter().any(|(k, v)| k == "hatch" || code(v)),
            Json::Arr(a) => a.iter().any(code),
            _ => false,
        }
    }
    let sections = entry.obj().unwrap_or(&[]);
    sections.iter().any(|(section, v)| match section.as_str() {
        "state" => v
            .obj()
            .unwrap_or(&[])
            .iter()
            .any(|(_, own)| says(own, field)),
        "forms" => code(v) || says(v, field),
        _ => says(v, field),
    })
}

/// Which entries a world keeps of its own though the release has others, and how many a fork's start pins: kept in the
/// world's folder by each stage and take, read by its next start for `health.json` ([`tell`]).
#[derive(Default)]
pub(crate) struct Kept {
    /// Each kind and why.
    held: Vec<(String, String)>,
    pinned: usize,
}

impl Kept {
    const FILE: &str = "entries.held";

    /// From a plan's lines, `entries.<name>: <kind>: <why>` each: a kind held for more than one reason is listed once,
    /// with the first and how many more (one of 31 places gone has 31).
    pub fn of(lines: &[String], pinned: usize) -> Kept {
        let mut reasons: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for line in lines {
            if let Some((name, rest)) = line.split_once(": ")
                && let Some((kind, why)) = rest.split_once(": ")
            {
                reasons
                    .entry(kind)
                    .or_default()
                    .push(format!("{name}: {why}"));
            }
        }
        let held = reasons.into_iter().map(|(kind, why)| {
            let more = match why.len() {
                1 => String::new(),
                n => format!(" (and {} more)", n - 1),
            };
            (kind.to_owned(), format!("{}{more}", why[0]))
        });
        Kept {
            held: held.collect(),
            pinned,
        }
    }

    /// The list of the world at `dir`; none, nothing kept.
    pub fn read(dir: &Path) -> Kept {
        let text = std::fs::read_to_string(dir.join(Self::FILE)).unwrap_or_default();
        let v = json::parse(&text).unwrap_or(Json::Obj(Vec::new()));
        let rows = v.get("held").and_then(Json::arr).unwrap_or(&[]).iter();
        let word = |r: &Json, k: &str| r.get(k).and_then(Json::str).map(str::to_owned);
        Kept {
            held: rows
                .filter_map(|r| Some((word(r, "kind")?, word(r, "why")?)))
                .collect(),
            pinned: match v.get("pinned") {
                Some(Json::Int(n)) => usize::try_from(*n).unwrap_or(0),
                _ => 0,
            },
        }
    }

    /// This list after a take of `offered`, which found `now`: what it did not offer is as it was.
    pub fn with(mut self, now: Kept, offered: &BTreeSet<String>) -> Kept {
        self.held.retain(|(kind, _)| !offered.contains(kind));
        self.held.extend(now.held);
        self.held.sort();
        self.pinned = self.pinned.max(now.pinned);
        self
    }

    fn rows(&self) -> String {
        let row = |(kind, why): &(String, String)| {
            let of = |k: &str, v: &str| (k.to_owned(), Json::s(v));
            Json::Obj(vec![of("kind", kind), of("why", why)])
        };
        Json::Arr(self.held.iter().map(row).collect()).to_json()
    }

    /// Kept in the world's folder, whole or not at all; no file when nothing is kept. A list that cannot be written is
    /// said and stops nothing: the plan's lines name the same.
    pub fn write(&self, dir: &Path) {
        let done = if self.held.is_empty() && self.pinned == 0 {
            match std::fs::remove_file(dir.join(Self::FILE)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            let text = format!("{{\"held\":{},\"pinned\":{}}}\n", self.rows(), self.pinned);
            write_whole(dir, Self::FILE, &text)
        };
        if let Err(e) = done {
            eprintln!("worldd entries: {} not kept: {e}", Self::FILE);
        }
    }
}

/// The start of the world at `dir`: which library entries it keeps of its own, in its log and in `health.json`.
pub(crate) fn tell(dir: &Path) {
    let kept = Kept::read(dir);
    if kept.held.is_empty() && kept.pinned == 0 {
        return;
    }
    let kinds: Vec<&str> = kept.held.iter().map(|(k, _)| k.as_str()).collect();
    eprintln!(
        "worldd: entries.held: {} kinds on the world's own entry, not the release's (health.json says why): {}; {} pinned",
        kinds.len(),
        kinds.join(" "),
        kept.pinned
    );
    let _ = worldd::measures::ENTRIES_HELD.set((kept.rows(), kept.pinned));
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::encode::Name;

    /// A stage's list replaces the last; a take's only what it offered.
    #[test]
    fn i7412_what_a_world_keeps_is_listed_until_an_entry_of_it_is_taken() {
        let d = std::env::temp_dir().join(format!("souls-held-list-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let line =
            |kind: &str| format!("entries.state-removed: {kind}: state field a is gone, and \"b\"");
        let kinds =
            |d: &Path| -> Vec<String> { Kept::read(d).held.into_iter().map(|(k, _)| k).collect() };
        Kept::of(&[line("x:a"), line("x:b")], 0).write(&d);
        assert_eq!(kinds(&d), ["x:a", "x:b"]);
        assert_eq!(
            Kept::read(&d).held[0].1,
            "entries.state-removed: state field a is gone, and \"b\""
        );
        let offered = BTreeSet::from(["x:b".to_owned(), "x:c".to_owned()]);
        Kept::read(&d)
            .with(Kept::of(&[line("x:c")], 0), &offered)
            .write(&d);
        assert_eq!(kinds(&d), ["x:a", "x:c"], "x:b taken, x:a not offered");
        let twice = Kept::of(&[line("x:a"), line("x:a"), line("x:a")], 0);
        assert_eq!(twice.held.len(), 1);
        assert!(twice.held[0].1.ends_with(" (and 2 more)"));
        Kept::of(&[], 3).write(&d);
        assert_eq!((kinds(&d).len(), Kept::read(&d).pinned), (0, 3));
        Kept::default().write(&d);
        assert!(!d.join("entries.held").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A thing counts for its own kind and for the entry it borrows, and a kind of no thing carries nothing.
    #[test]
    fn i7412_a_thing_counts_for_its_kind_and_for_the_entry_it_borrows() {
        let mut t = Things::default();
        let entry = Value::Text(Name::new("test:stool").unwrap());
        t.add(
            "test:sofa@00",
            &BTreeMap::from([(import_eden::F_ENTRY, entry), (62, Value::Uint(0))]),
        );
        t.add("test:stool@11", &BTreeMap::from([(62, Value::Uint(5))]));
        t.add("test:stool_activity@22", &BTreeMap::new());
        assert_eq!(t.carrying("test:stool", 62), 2);
        assert_eq!(t.carrying("test:sofa", 62), 1);
        assert_eq!(t.carrying("test:stool", 63), 0);
        assert_eq!(t.carrying("test:bench", 62), 0);
    }

    /// #9512: a link counts at each end's kind, a thing in a slot for the kind it is in and its slot's number.
    #[test]
    fn i9512_links_and_what_is_in_a_slot_count_for_their_kind() {
        let id = |n: u64| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let node = |kind: &str, inside: Option<(u64, u64)>| NodeState {
            kind: Name::new(kind).unwrap(),
            parent: inside.map(|(p, _)| id(p)),
            slot: inside.map(|(_, s)| s),
            audience: replica::world_model::Audience::Everyone,
            fields: BTreeMap::new(),
            place: None,
            motion: None,
        };
        let nodes = BTreeMap::from([
            (id(1), node("test:box@00", None)),
            (id(2), node("test:dot@00", Some((1, 1)))),
            (id(3), node("test:dot@00", Some((1, 2)))),
            (id(4), node("test:body@00", None)),
        ]);
        let link = |a: u64, b: u64| LinkState {
            ty: Name::new("test:user").unwrap(),
            ends: [id(a), id(b)],
            owner: replica::world_model::End::First,
            audience: replica::world_model::Audience::Everyone,
        };
        let mut t = Things::default();
        t.add_all(&nodes, [link(4, 1), link(2, 3)].iter());
        assert_eq!(t.linked("test:box", "test:user"), 1);
        assert_eq!(t.linked("test:dot", "test:user"), 1, "both ends: once");
        assert_eq!(t.linked("test:box", "test:other"), 0);
        let inside = [1, 2, 3].map(|slot| t.filling("test:box", slot));
        assert_eq!(inside, [1, 1, 0]);
        assert_eq!(t.filling("test:dot", 1), 0);
    }

    #[test]
    fn i7412_an_entry_reads_a_field_of_another_kind() {
        let of = |text: &str| json::parse(text).unwrap();
        let pours = of(r#"{"state":{"level":{"n":28}},"forms":{"pour":{"effects":[
                {"change":"transfer","field":"level","into_field":"soup"}]}}}"#);
        assert!(reads(&pours, "soup"));
        assert!(reads(&pours, "level"), "the same name at both ends");
        assert!(!reads(&pours, "stand_mm"));
        let has = of(r#"{"state":{"level":{"n":28,"type":"int"}}}"#);
        assert!(!reads(&has, "level"), "only declared");
        let shows = of(r#"{"looks":{"shows":{"link":"follows","field":"slide"}}}"#);
        assert!(reads(&shows, "slide"));
        let stock = of(r#"{"stock":{"books":{"kind":"test:book","carries":["title"]}}}"#);
        assert!(reads(&stock, "title"));
        let runs = of(r#"{"forms":{"move":{"hatch":{"code":"x"}}}}"#);
        assert!(reads(&runs, "anything"), "code");
        let named = of(r#"{"points":{"hatch":{"at_mm":[0,0,0]}}}"#);
        assert!(!reads(&named, "anything"));
    }

    #[test]
    fn i7412_a_field_is_open_when_everyone_may_see_it() {
        let of = |text: &str| json::parse(text).unwrap();
        let all = of(r#"{"n":62,"audience":{"rule":"everyone"}}"#);
        let some = of(r#"{"n":62,"audience":{"rule":"linked","link":"player"}}"#);
        let plain = of(r#"{"kind":"a:b"}"#);
        assert!(open(&plain, "x", &all));
        assert!(!open(&plain, "x", &some));
        assert!(!open(&plain, "x", &of(r#"{"n":62}"#)), "none said");
        let shut = of(r#"{"closed":{"audience":{"rule":"creator"},"fields":["x"]}}"#);
        assert!(!open(&shut, "x", &all));
        assert!(open(&shut, "y", &all));
    }
}
