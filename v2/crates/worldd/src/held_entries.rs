//! Whether a state field a library's entry no longer has may go from a world's own entry of the kind (#7412), read from
//! the world itself.
//!
//! An entry declares a state field and its default; a thing carries the field only once something wrote it: a form, a
//! maker, an edit, or the seed. A value that nobody uses is no reason to keep an old entry for good (#12205): it stays in
//! its thing, under a number that no entry names, so nobody finds it, the past reads as it did, and the entry
//! that a rollback brings back finds it again. No later field gets it either (`entries.state-number-held`). So a field
//! that is gone holds the change only when
//!
//! - not everyone may see it (`open`): what says who may goes with the field, and a value may be written until the
//!   restart that reads the new entry; or
//! - the kind has roles: its open activity goes on over the restart, by the new entry's forms, from what the old one's
//!   left in it; or
//! - a body is in one of the places of a thing that carries it ([`Things::bodies_in`]), until it has left; or
//! - an entry the world keeps may read it ([`reads`]): the world's own, one held itself, or a creator's.
//!
//! What is read is every node of the world, whatever it is in: its newest checkpoint, then the log's whole records after
//! it, up to when the plan is made. That is the things on the ground, in hands, in slots, in closed containers and on
//! their way to another zone. A removed thing is in neither, and the edits that could bring one back are in memory only,
//! so none outlives the restart that reads the new entries. A stock's things not yet taken are made from the entries. A
//! template's worlds have folders of their own.
//!
//! The same is so of a place gone, renumbered or taking less, of a role gone and of a value gone: only who uses it, now,
//! holds the entry ([`User`], [`Things::users`], [`Things::members`], [`Things::values`]).
//!
//! What a thing is given between the plan and that restart is looked for once more at that start
//! (`entries_upgrade::again`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use replica::effects::{LinkState, NodeState};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::defined;
use replica::pose::Pose;
use replica::rules::json::{self, Value as Json};
use replica::world_model::{plain, show};
use supervisor::deploy::write_whole;

use crate::serve;

/// How a slot of a thing is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    /// It is in it: somebody seated or asleep there, a thing lying or held there.
    In,
    /// An open crew carries its load there (`sim::activity::carry::F_GOAL`).
    Goal,
    /// A part taken from there is laid back there (`sim::activity::carry::F_ORIGIN`).
    Origin,
    /// It stands with a list of its own places, by number (`sim::ground::scene::F_SLOTS`).
    Listed,
}

/// The kind of a Soul's body.
const BODY: &str = "souls:body";

/// How a thing uses a slot of its own ([`Use::Listed`]), for the log.
pub(crate) const OWN_LIST: &str = "stands with a list of its own places";

/// One that uses a slot by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct User {
    pub who: Id,
    /// The kinds it counts for ([`Things::names`]).
    pub kinds: BTreeSet<String>,
    /// The thing whose slot it is.
    pub on: Id,
    pub how: Use,
}

impl User {
    /// Who it is and where, for the log.
    pub fn said(&self) -> String {
        let kind = self.kinds.iter().next().map_or("", String::as_str);
        let (who, on) = (show(self.who), show(self.on));
        match self.how {
            Use::In => format!("{who} ({kind}) is in it at {on}"),
            Use::Goal => format!("the crew {who} carries its load to it at {on}"),
            Use::Origin => format!("{who} ({kind}) goes back to it at {on}"),
            Use::Listed => format!("{who} ({kind}) {OWN_LIST}"),
        }
    }
}

/// The world's things, as far as the entries go.
#[derive(Default)]
pub(crate) struct Things {
    /// How many links of each type are at them, by the kind (and the entry) they are of.
    linked: BTreeMap<String, BTreeMap<String, usize>>,
    /// Who uses each of their slots, by the same kinds and the slot's number.
    users: BTreeMap<String, BTreeMap<u64, Vec<User>>>,
    /// The members of their open activities, by the same kinds: the activity, the member's body and its role as the
    /// entry names it.
    members: BTreeMap<String, Vec<(Id, Option<Id>, String)>>,
    /// Their open activities, by the same kinds.
    opened: BTreeMap<String, Vec<Id>>,
    /// The words and numbers they carry, by the same kinds and the field.
    values: BTreeMap<String, BTreeMap<u64, Vec<(Id, Value)>>>,
    /// The nodes of each of the same kinds.
    of: BTreeMap<String, Vec<Id>>,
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
        out.add_all(&state.nodes, &state.nodes, state.links.values());
        for f in state.in_flight.values() {
            out.add_all(&f.nodes, &state.nodes, f.links.values());
        }
        for (_, full, bytes) in defined::nodes(world.tree()) {
            if let Some(d) = defined::stored(&full, &bytes) {
                out.made.push((plain(&full).to_owned(), d.entry.clone()));
            }
        }
        Ok(out)
    }

    /// Some of the world's nodes and their links: what each carries, the links at it and who uses its slots. `around`
    /// are the nodes these may name besides themselves (something on its way goes back to a place outside it).
    pub fn add_all<'a>(
        &mut self,
        nodes: &BTreeMap<Id, NodeState>,
        around: &BTreeMap<Id, NodeState>,
        links: impl Iterator<Item = &'a LinkState>,
    ) {
        let names = |n: &NodeState| Self::names(n.kind.as_str(), &n.fields);
        for (id, n) in nodes {
            self.add(*id, n.kind.as_str(), &n.fields);
            let mut uses = Vec::new();
            if let (Some(on), Some(slot)) = (n.parent, n.slot) {
                uses.push((on, slot, Use::In));
            }
            if let Some(Value::Array(goal)) = n.fields.get(&sim::activity::carry::F_GOAL)
                && let [on, Value::Uint(slot)] = goal.as_slice()
                && let Ok(on) = replica::effects::read_id(on)
            {
                uses.push((on, *slot, Use::Goal));
            }
            if let Some(Value::Array(origin)) = n.fields.get(&sim::activity::carry::F_ORIGIN)
                && let [pose] = origin.as_slice()
                && let Ok(pose) = Pose::from_value(pose)
                && let Some(slot) = pose.frame.slot
            {
                uses.push((pose.frame.node, slot, Use::Origin));
            }
            if let Some(Value::Array(rows)) = n.fields.get(&sim::ground::scene::F_SLOTS) {
                for row in rows {
                    if let Value::Array(row) = row
                        && let Some(Value::Uint(slot)) = row.first()
                    {
                        uses.push((*id, *slot, Use::Listed));
                    }
                }
            }
            for (on, slot, how) in uses {
                let Some(at) = nodes.get(&on).or_else(|| around.get(&on)) else {
                    continue;
                };
                for name in names(at) {
                    let slots = self.users.entry(name).or_default();
                    slots.entry(slot).or_default().push(User {
                        who: *id,
                        kinds: names(n),
                        on,
                        how,
                    });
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

    /// One node by its id: its kind, what it carries, and who takes part in it when it is an activity.
    pub fn add(&mut self, id: Id, kind: &str, fields: &BTreeMap<u64, Value>) {
        let kind = plain(kind);
        for name in Self::names(kind, fields) {
            let values = self.values.entry(name.clone()).or_default();
            for (field, v) in fields {
                values.entry(*field).or_default().push((id, v.clone()));
            }
            if kind.ends_with("_activity") {
                self.opened.entry(name.clone()).or_default().push(id);
                let rows = fields.get(&replica::activity::F_MEMBERS);
                let rows = match rows {
                    Some(Value::Array(rows)) => rows.as_slice(),
                    _ => &[],
                };
                for row in rows {
                    let Value::Array(row) = row else { continue };
                    if let Some(Value::Text(role)) = row.first() {
                        let body = row.get(1).and_then(|b| replica::effects::read_id(b).ok());
                        let of = self.members.entry(name.clone()).or_default();
                        // The row names it in full (`eden:pupil`), the entry by its own name (#12025).
                        let role = role.as_str().rsplit(':').next().unwrap_or_default();
                        of.push((id, body, role.to_owned()));
                    }
                }
                continue;
            }
            self.of.entry(name).or_default().push(id);
        }
    }

    /// The bodies in a slot of one of `things`, each of `kind`.
    pub fn bodies_in(&self, kind: &str, things: &[Id]) -> Vec<&User> {
        let all = self.users.get(kind).into_iter().flat_map(BTreeMap::values);
        all.flatten()
            .filter(|u| u.how == Use::In && u.kinds.contains(BODY) && things.contains(&u.on))
            .collect()
    }

    /// How many links of the tree's type `ty` are at things of `kind`.
    pub fn linked(&self, kind: &str, ty: &str) -> usize {
        let of = self.linked.get(kind).and_then(|c| c.get(ty));
        of.copied().unwrap_or(0)
    }

    /// How many nodes are in slot number `slot` of things of `kind`.
    pub fn filling(&self, kind: &str, slot: u64) -> usize {
        let users = self.users(kind, slot).iter();
        users.filter(|u| u.how == Use::In).count()
    }

    /// Who uses slot number `slot` of things of `kind`.
    pub fn users(&self, kind: &str, slot: u64) -> &[User] {
        let of = self.users.get(kind).and_then(|c| c.get(&slot));
        of.map_or(&[], Vec::as_slice)
    }

    /// The members of the open activities of `kind`: the activity, the member's body and its role.
    pub fn members(&self, kind: &str) -> &[(Id, Option<Id>, String)] {
        self.members.get(kind).map_or(&[], Vec::as_slice)
    }

    /// The open activities of `kind`.
    pub fn opened(&self, kind: &str) -> &[Id] {
        self.opened.get(kind).map_or(&[], Vec::as_slice)
    }

    /// What things of `kind` carry in field `n`.
    pub fn values(&self, kind: &str, n: u64) -> &[(Id, Value)] {
        let of = self.values.get(kind).and_then(|c| c.get(&n));
        of.map_or(&[], Vec::as_slice)
    }

    /// The things of `kind`, its activities left out.
    pub fn of(&self, kind: &str) -> &[Id] {
        self.of.get(kind).map_or(&[], Vec::as_slice)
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

/// Which entries a world keeps of its own though the release has others: kept in the
/// world's folder by each stage and take, read by its next start for `health.json` ([`tell`]).
#[derive(Default)]
pub(crate) struct Kept {
    /// Each kind and why.
    held: Vec<(String, String)>,
}

impl Kept {
    const FILE: &str = "entries.held";

    /// From a plan's lines, `entries.<name>: <kind>: <why>` each: a kind held for more than one reason is listed once,
    /// with the first and how many more (one of 31 places gone has 31).
    pub fn of(lines: &[String]) -> Kept {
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
        }
    }

    /// This list after a take of `offered`, which found `now`: what it did not offer is as it was.
    pub fn with(mut self, now: Kept, offered: &BTreeSet<String>) -> Kept {
        self.held.retain(|(kind, _)| !offered.contains(kind));
        self.held.extend(now.held);
        self.held.sort();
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
        let done = if self.held.is_empty() {
            match std::fs::remove_file(dir.join(Self::FILE)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            let text = format!("{{\"held\":{}}}\n", self.rows());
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
    if kept.held.is_empty() {
        return;
    }
    let kinds: Vec<&str> = kept.held.iter().map(|(k, _)| k.as_str()).collect();
    eprintln!(
        "worldd: entries.held: {} kinds on the world's own entry, not the release's (health.json says why): {}",
        kinds.len(),
        kinds.join(" ")
    );
    let _ = worldd::measures::ENTRIES_HELD.set(kept.rows());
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
        Kept::of(&[line("x:a"), line("x:b")]).write(&d);
        assert_eq!(kinds(&d), ["x:a", "x:b"]);
        assert_eq!(
            Kept::read(&d).held[0].1,
            "entries.state-removed: state field a is gone, and \"b\""
        );
        let offered = BTreeSet::from(["x:b".to_owned(), "x:c".to_owned()]);
        Kept::read(&d)
            .with(Kept::of(&[line("x:c")]), &offered)
            .write(&d);
        assert_eq!(kinds(&d), ["x:a", "x:c"], "x:b taken, x:a not offered");
        let twice = Kept::of(&[line("x:a"), line("x:a"), line("x:a")]);
        assert_eq!(twice.held.len(), 1);
        assert!(twice.held[0].1.ends_with(" (and 2 more)"));
        Kept::default().write(&d);
        assert!(!d.join("entries.held").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A thing counts for its own kind and for the entry it borrows, and a kind of no thing carries nothing.
    #[test]
    fn i7412_a_thing_counts_for_its_kind_and_for_the_entry_it_borrows() {
        let mut t = Things::default();
        let id = |n: u64| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let entry = Value::Text(Name::new("test:stool").unwrap());
        t.add(
            id(1),
            "test:sofa@00",
            &BTreeMap::from([(import_eden::F_ENTRY, entry), (62, Value::Uint(0))]),
        );
        t.add(
            id(2),
            "test:stool@11",
            &BTreeMap::from([(62, Value::Uint(5))]),
        );
        t.add(id(3), "test:stool_activity@22", &BTreeMap::new());
        assert_eq!(t.values("test:stool", 62).len(), 2);
        assert_eq!(t.values("test:sofa", 62).len(), 1);
        assert_eq!(t.values("test:stool", 63).len(), 0);
        assert_eq!(t.values("test:bench", 62).len(), 0);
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
            fields: Default::default(),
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
        t.add_all(&nodes, &nodes, [link(4, 1), link(2, 3)].iter());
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
