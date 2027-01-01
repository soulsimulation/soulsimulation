//! G4's acceptance (#2795): content hashes after undo and redo (A1), logged batches whose cause names the reversed
//! batch with no earlier log byte changed (A2), the same ids back (A3), refusals that change nothing (A4), rewinding to
//! a step and the bound (A5). Each batch is checked on a frozen copy, committed through the history and appended to
//! K4's log on a disk in memory.

use super::keep_tests::same_again;
use super::*;
use crate::edit::plan;
use crate::log::{Log, Mem};
use replica::edit::{Edit, Op, Ref, Spot, check, reverses};
use replica::effects::{FIXTURE_HEADER, Header, fixture_bytes};
use replica::hash::{node_hash, state_hash};
use replica::ids::{Minter, Scope};
use replica::pose::{Quat, Support, Vec3};
use replica::rules::json::Value as J;
use replica::world_model::Kind;

const FIELD: u64 = 1;

pub(super) fn spot(x: i64, slot: Option<u64>) -> Spot {
    Spot {
        slot,
        position: Vec3::new(x, 0, 0),
        orientation: Quat::IDENTITY,
        support: if slot.is_some() {
            Support::Slot
        } else {
            Support::None
        },
    }
}

pub(super) fn kind(header: &Header, plain: &str) -> Name {
    header
        .kinds
        .iter()
        .find(|k| k.as_str().split('@').next() == Some(plain))
        .expect("a pinned kind")
        .clone()
}

fn ok() -> impl FnMut(&Replica, &[Effect]) -> Result<(), Refused> {
    |_, _| Ok(())
}

pub(super) struct W {
    pub(super) header: Header,
    world: World,
    pub(super) root: Id,
    pub(super) live: Replica,
    minter: Minter,
    intents: Minter,
    disk: Mem,
    log: Log<Mem>,
    records: u64,
    pub(super) history: History,
    pub(super) at: Micros,
}

impl W {
    pub(super) fn new(limit: usize) -> W {
        let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
        W::under(Header::read(&bytes).expect("a header"), limit)
    }

    fn under(header: Header, limit: usize) -> W {
        let names = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect();
        let thing = |children: &[&str], slots: Vec<(u64, &[&str])>| Kind {
            owner: "thing".to_owned(),
            children: names(children),
            slots: slots.into_iter().map(|(s, l)| (s, names(l))).collect(),
            hands: None,
            fields: Default::default(),
        };
        let kinds = BTreeMap::from([
            (
                kind(&header, "souls:place").as_str().to_owned(),
                thing(&["souls:room"], vec![]),
            ),
            (
                kind(&header, "souls:room").as_str().to_owned(),
                thing(&["souls:crate", "souls:key"], vec![]),
            ),
            (
                kind(&header, "souls:crate").as_str().to_owned(),
                thing(&[], vec![(1, &["souls:key"])]),
            ),
            (
                kind(&header, "souls:key").as_str().to_owned(),
                thing(&[], vec![]),
            ),
        ]);
        let mut minter = Minter::new(header.lineage);
        let root = minter.mint().expect("an id");
        let disk = Mem::default();
        let (log, _) = Log::open(Mem(disk.0.clone()), 1).expect("a log");
        W {
            live: Replica::start(header.stored()).expect("a replica"),
            header,
            world: World {
                creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
                kinds,
            },
            root,
            minter,
            intents: Minter::new(Scope([0x11; 16])),
            disk,
            log,
            records: 0,
            history: History::with_limit(limit),
            at: 0,
        }
    }

    fn creator(&self) -> Actor {
        Actor::Creator(self.world.creator)
    }

    fn append(&mut self, part: &Part) {
        self.records = self.log.append(part.stored().to_vec()).expect("appended") + 1;
    }

    pub(super) fn edit(&mut self, ops: Vec<Op>, step: Option<&str>) -> Committed {
        let edit = Edit {
            claim: None,
            intent: self.intents.mint().expect("an id"),
            actor: self.creator(),
            planned: self.live.version(),
            ops,
        };
        let copy = self.live.frozen();
        let checked = check(edit, &copy, &self.world).expect("checked");
        let planned = plan(checked, &copy, None).expect("planned");
        self.at += 1_000;
        let step = step.map(|s| Step {
            build: "house".to_owned(),
            name: s.to_owned(),
        });
        let c = self
            .history
            .edit(
                &mut self.live,
                &mut self.minter,
                &planned,
                &[],
                self.at,
                step,
            )
            .expect("committed");
        self.append(&c.part);
        same_again(&self.history, self.root);
        c
    }

    pub(super) fn undo(&mut self, rule: Rule<'_>) -> Result<Reversed, Refused> {
        self.at += 1_000;
        let actor = self.creator();
        let r = self
            .history
            .undo(&mut self.live, &self.world, actor, self.at, rule)?;
        self.append(&r.part);
        same_again(&self.history, self.root);
        Ok(r)
    }

    pub(super) fn redo(&mut self) -> Result<Reversed, Refused> {
        self.at += 1_000;
        let actor = self.creator();
        let r = self
            .history
            .redo(&mut self.live, &self.world, actor, self.at, &mut ok())?;
        self.append(&r.part);
        same_again(&self.history, self.root);
        Ok(r)
    }

    /// An undo, or with `redo` a redo, that puts each thing of `asides` where they say.
    pub(super) fn turn(&mut self, redo: bool, asides: &Asides) -> Result<Reversed, Refused> {
        let found = Found {
            asides: asides.clone(),
            ..Found::default()
        };
        self.finds(redo, &found)
    }

    /// The same that leaves what `held` names. What it writes is what its preview says without them.
    pub(super) fn leaves(&mut self, redo: bool, held: &Held) -> Result<Reversed, Refused> {
        let (actor, at) = (self.creator(), self.at + 1_000);
        let would = (self.history).preview(redo, None, &self.live, &self.world, actor, at)?;
        let (effects, _) = would.without(held, &self.live)?;
        let found = Found {
            held: held.clone(),
            ..Found::default()
        };
        let r = self.finds(redo, &found)?;
        assert_eq!(r.part.effects, effects);
        Ok(r)
    }

    fn finds(&mut self, redo: bool, found: &Found) -> Result<Reversed, Refused> {
        self.turns((redo, None), found)
    }

    /// The undo, or the redo, of the edit of this `first`, which writes what its preview says.
    fn undo_of(&mut self, first: u64) -> Result<Reversed, Refused> {
        self.previewed((false, Some(first)))
    }

    fn redo_of(&mut self, first: u64) -> Result<Reversed, Refused> {
        self.previewed((true, Some(first)))
    }

    fn previewed(&mut self, (redo, of): (bool, Option<u64>)) -> Result<Reversed, Refused> {
        let (actor, at) = (self.creator(), self.at + 1_000);
        let would = (self.history).preview(redo, of, &self.live, &self.world, actor, at);
        let r = self.turns((redo, of), &Found::default());
        match would {
            Ok(would) => {
                assert_eq!(would.of(), of);
                let again = r.as_ref().map(|r| r.part.effects.clone());
                assert_eq!(again.as_ref(), Ok(&would.effects));
            }
            Err(e) => assert_eq!(Some(&e), r.as_ref().err()),
        }
        r
    }

    fn turns(&mut self, turn: (bool, Option<u64>), found: &Found) -> Result<Reversed, Refused> {
        self.at += 1_000;
        let (actor, live) = (self.creator(), &mut self.live);
        let r = self
            .history
            .turn(turn, live, &self.world, actor, self.at, found, &mut ok())?;
        self.append(&r.part);
        same_again(&self.history, self.root);
        Ok(r)
    }

    /// One effect from the world itself, written by `node`: what a Soul or a rule might do between edits.
    pub(super) fn foreign(&mut self, node: Id, change: Change) -> Arc<Part> {
        self.foreign_by(Actor::World, node, change)
    }

    /// The same by `actor`.
    pub(super) fn foreign_by(&mut self, actor: Actor, node: Id, change: Change) -> Arc<Part> {
        let rest = Rest::new();
        self.writes(
            actor,
            vec![(node, Body::Changes(vec![ChangeRec { change, rest }]))],
        )
    }

    /// `actor` takes `node` from what it is in to `pose` in another.
    pub(super) fn crosses(&mut self, actor: Actor, node: Id, pose: Pose) {
        use replica::effects::TransferRec;
        let transfer = self.intents.mint().expect("an id");
        let leave = TransferRec::Leave {
            transfer,
            node,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose,
        };
        let carried = Vec::new();
        let arrive = TransferRec::Arrive { transfer, carried };
        let bodies = [(node, leave), (pose.frame.node, arrive)];
        let bodies = bodies.map(|(n, t)| (n, Body::Transfer(t)));
        self.writes(actor, bodies.into());
    }

    fn writes(&mut self, actor: Actor, bodies: Vec<(Id, Body)>) -> Arc<Part> {
        self.at += 1_000;
        let cause = match actor {
            Actor::World => Cause::World,
            _ => Cause::Intent(self.intents.mint().expect("an id")),
        };
        let effect = |(k, (node, body)): (usize, (Id, Body))| Effect {
            envelope: Envelope {
                sequence: self.live.version() + k as u64,
                at: self.at,
                cause,
                actor,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        };
        let effects: Vec<Effect> = bodies.into_iter().enumerate().map(effect).collect();
        let part = write(&mut self.live, &effects).expect("written");
        self.history.saw(&part);
        self.append(&part);
        part
    }

    /// Somebody else sets `field` of `node`.
    pub(super) fn sets(&mut self, node: Id, field: u64, to: Value) {
        let by = None;
        self.foreign(
            node,
            Change::Set {
                node,
                field,
                to,
                by,
            },
        );
    }

    /// Somebody else puts a new `plain` in `parent` at `at`.
    pub(super) fn puts(&mut self, parent: Id, plain: &str, at: Spot) -> Id {
        let node = self.minter.mint().expect("an id");
        let kind = kind(&self.header, plain);
        let change = Change::Create {
            node,
            kind,
            pose: at.pose(parent),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        self.foreign(parent, change);
        node
    }

    fn hashes(&self, ids: &[Id]) -> Vec<Option<replica::ids::Hash>> {
        ids.iter()
            .map(|id| node_hash(self.live.tree(), *id))
            .collect()
    }

    fn state(&self) -> replica::ids::Hash {
        state_hash(self.live.tree()).expect("a hash")
    }

    /// The log's bytes once every record appended is on the disk.
    fn disk(&self) -> Vec<u8> {
        self.log.wait_durable(self.records).expect("durable");
        self.disk.0.lock().expect("the disk").bytes.clone()
    }

    /// A room under the root with a crate in it (field 1 = 1) and a key in the crate's slot (field 1 = 0).
    pub(super) fn furnish(&mut self, step: Option<&str>) -> (Id, Id, Id, Committed) {
        let h = self.header.clone();
        let mut ops = vec![
            place(
                0,
                &kind(&h, "souls:room"),
                Ref::Node(self.root),
                spot(0, None),
            ),
            place(1, &kind(&h, "souls:crate"), Ref::New(0), spot(2, None)),
            place(2, &kind(&h, "souls:key"), Ref::New(1), spot(0, Some(1))),
        ];
        for (i, v) in [(1, 1), (2, 0)] {
            if let Op::Place { fields, .. } = &mut ops[i] {
                fields.insert(FIELD, Value::Uint(v));
            }
        }
        let c = self.edit(ops, step);
        (c.names[&0], c.names[&1], c.names[&2], c)
    }

    fn set(&mut self, node: Id, to: u64, step: Option<&str>) -> Committed {
        self.edit(
            vec![Op::Set {
                node: Ref::Node(node),
                field: FIELD,
                to: Value::Uint(to),
            }],
            step,
        )
    }
}

pub(super) fn place(name: u64, kind: &Name, parent: Ref, at: Spot) -> Op {
    Op::Place {
        name,
        kind: kind.clone(),
        parent,
        at,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

/// The fields of `node` as they read, but for the sky's, each by its hash.
fn reads(w: &W, node: Id) -> BTreeMap<u64, replica::ids::Hash> {
    let unset = Unset::on(w.live.tree(), &w.history.states);
    let sky = |k: &u64| SKY.iter().any(|facts| facts.contains(k));
    left::fields(&unset, node, (0..200).filter(|k| !sky(k)))
}

/// What `r` left as it is.
pub(super) fn facts(r: &Reversed) -> Vec<(Id, Fact)> {
    r.stays.iter().map(|s| (s.thing, s.fact)).collect()
}

fn first(part: &Part) -> u64 {
    part.effects[0].envelope.sequence
}

// --- A1 ---------------------------------------------------------------------------------------------------------------

#[test]
fn a1_undo_and_redo_give_back_the_content_hashes_before_and_after() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let h = w.header.clone();
    let ids = [room, cr, key, w.minter_peek()];
    let before = w.hashes(&ids);
    // One batch: set the crate, move it, place another crate.
    let c = w.edit(
        vec![
            Op::Set {
                node: Ref::Node(cr),
                field: FIELD,
                to: Value::Uint(2),
            },
            Op::Move {
                node: Ref::Node(cr),
                at: spot(5, None),
            },
            place(0, &kind(&h, "souls:crate"), Ref::Node(room), spot(-3, None)),
        ],
        None,
    );
    assert_eq!(c.names[&0], ids[3]);
    let after = w.hashes(&ids);
    assert_ne!(before, after);
    w.undo(&mut ok()).expect("undone");
    assert_eq!(
        w.hashes(&ids),
        before,
        "after undo: the hashes before the edit"
    );
    w.redo().expect("redone");
    assert_eq!(w.hashes(&ids), after, "after redo: the hashes after it");
    println!(
        "edit, undo, redo: the 4 touched nodes' hashes equal those before the edit after undo, those after it after redo"
    );
}

impl W {
    /// The id the world's minter gives next.
    fn minter_peek(&self) -> Id {
        let mut m = self.minter.clone();
        m.mint().expect("an id")
    }
}

// --- A2 ---------------------------------------------------------------------------------------------------------------

#[test]
fn a2_undo_and_redo_are_logged_batches_naming_what_they_reverse() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let edit = w.set(cr, 2, None);
    let disk = w.disk();
    let undo = w.undo(&mut ok()).expect("undone");
    assert_eq!(undo.reverses, first(&edit.part));
    for e in &undo.part.effects {
        assert_eq!(e.envelope.cause, Cause::Effect(first(&edit.part)));
        assert_eq!(e.envelope.actor, w.creator());
        assert_eq!(reverses(e), Some(first(&edit.part)));
    }
    let redo = w.redo().expect("redone");
    for e in &redo.part.effects {
        assert_eq!(e.envelope.cause, Cause::Effect(first(&undo.part)));
        assert_eq!(reverses(e), Some(first(&undo.part)));
    }
    assert!(edit.part.effects.iter().all(|e| reverses(e).is_none()));
    let now = w.disk();
    assert!(
        now.len() > disk.len() && now.starts_with(&disk),
        "no earlier log byte changes"
    );
    println!(
        "edit at {}, undo at {} (cause effect {}), redo at {} (cause effect {}); log {} -> {} bytes, prefix kept",
        first(&edit.part),
        first(&undo.part),
        undo.reverses,
        first(&redo.part),
        redo.reverses,
        disk.len(),
        now.len()
    );
}

// --- A3 ---------------------------------------------------------------------------------------------------------------

#[test]
fn a3_undoing_a_removal_brings_back_the_same_ids_and_redo_gives_back_the_same_ids() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    // A link from the crate to the root: removing the room ends it, and undoing the removal brings it back.
    let link = w.minter.mint().expect("an id");
    w.foreign(
        cr,
        Change::Link {
            link,
            ty: Name::new("souls:near").expect("a name"),
            ends: [cr, w.root],
            owner: End::First,
            audience: Audience::Everyone,
        },
    );
    let ids = [w.root, room, cr, key];
    let before = w.hashes(&ids);
    w.edit(
        vec![Op::Remove {
            node: Ref::Node(room),
        }],
        None,
    );
    assert!(w.live.tree().handle(room).is_none() && w.live.tree().link(link).is_none());
    w.undo(&mut ok()).expect("undone");
    assert_eq!(
        w.hashes(&ids),
        before,
        "the same things, with their ids and the link"
    );
    assert!(w.live.tree().link(link).is_some());
    w.redo().expect("redone");
    assert!(w.live.tree().handle(cr).is_none());
    w.undo(&mut ok()).expect("undone again");
    assert_eq!(w.hashes(&ids), before);

    // A place undone and redone: the ids it minted come back.
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let ids = [room, cr, key];
    let placed = w.hashes(&ids);
    w.undo(&mut ok()).expect("undone");
    assert_eq!(w.hashes(&ids), vec![None, None, None]);
    w.redo().expect("redone");
    assert_eq!(w.hashes(&ids), placed, "redo gives back the same ids");
    println!(
        "removal undone: room, crate, key and link back by id; place redone: the same three ids"
    );
}

/// #10182, #4932: a thing that was on its way as it was removed, from stop to stop or driven, comes back where it was put
/// down last without the course it was on, which has gone on since; and one that keeps to a course by itself with it.
#[test]
fn i10182_a_removed_thing_comes_back_without_the_way_it_was_on() {
    let on_its_way = Value::Map([(5, Value::Array(vec![])), (6, Value::Uint(0))].into());
    let course = Value::Map([(1, Value::Uint(7))].into());
    for (says, keeps) in [
        (
            Some((F_CALLS, Value::Map([(3, Value::Uint(1))].into()))),
            false,
        ),
        (Some((F_STEER, on_its_way)), false),
        (None, true),
    ] {
        let mut w = W::new(KEPT_MOST);
        let (room, cr, ..) = w.furnish(None);
        let said = [(F_COURSE, course.clone())].into_iter().chain(says.clone());
        for (field, to) in said {
            let change = Change::Set {
                node: cr,
                field,
                to,
                by: None,
            };
            w.foreign(cr, change);
        }
        let node = Ref::Node(room);
        w.edit(vec![Op::Remove { node }], None);
        w.undo(&mut ok()).expect("undone");
        assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(1)), "what it had");
        for f in [F_COURSE, F_CALLS, F_STEER] {
            let has = keeps && f == F_COURSE;
            assert_eq!(
                field(&w, cr, f),
                has.then(|| course.clone()),
                "{f} of {says:?}"
            );
        }
    }
}

/// A thing removed takes its timers with it. Brought back it has them again, due when they were, each time it comes back;
/// only how long it may lie begins anew, which the world counts itself. Whose it is, who may use it and what is in it
/// come back too.
#[test]
fn i10401_a_removed_thing_comes_back_with_its_timers() {
    use replica::effects::TimerRec;
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    w.sets(cr, F_OWNER, Value::Uint(7));
    w.sets(cr, F_ACCESS, Value::Uint(1));
    let name = |n: &str| Name::new(n).expect("a name");
    for (node, form) in [
        (cr, "souls:refill"),
        (key, "souls:fade"),
        (cr, crate::expiry::ENDS),
    ] {
        let set = TimerRec::Set {
            timer: w.minter.mint().expect("an id"),
            due: 60_000_000,
            name: name(form),
        };
        w.writes(Actor::World, vec![(node, Body::Timers(vec![set]))]);
    }
    let pending = |w: &W| w.live.tree().timers().clone();
    let mut had = pending(&w);
    assert_eq!(had.len(), 3);
    had.retain(|_, t| t.name != name(crate::expiry::ENDS));
    let ids = [room, cr, key];
    let was = w.hashes(&ids);
    let node = Ref::Node(room);
    w.edit(vec![Op::Remove { node }], None);
    for round in 0..2 {
        assert_eq!(pending(&w).len(), 0, "none of a thing that is gone");
        assert_eq!(facts(&w.undo(&mut ok()).expect("undone")), []);
        assert_eq!(pending(&w), had, "round {round}");
        assert_eq!(w.hashes(&ids), was);
        w.redo().expect("redone");
    }
}

/// A thing given another entry to borrow keeps its timers, but one that comes due meanwhile finds no form of its name and
/// is cleared: with its own entry back it has that one again.
#[test]
fn i10401_a_thing_that_borrows_its_own_entry_again_has_its_timers() {
    use replica::effects::TimerRec;
    for fired in [false, true] {
        let mut w = W::new(KEPT_MOST);
        let (_, cr, ..) = w.furnish(None);
        let text = |n: &str| Value::Text(Name::new(n).expect("a name"));
        let set = |to: &str| Op::Set {
            node: Ref::Node(cr),
            field: replica::tree::F_BORROWS,
            to: text(to),
        };
        w.edit(vec![set("souls:crate")], None);
        let timer = w.minter.mint().expect("an id");
        let refill = TimerRec::Set {
            timer,
            due: 60_000_000,
            name: Name::new("souls:refill").expect("a name"),
        };
        w.writes(Actor::World, vec![(cr, Body::Timers(vec![refill]))]);
        let had = w.live.tree().timers().clone();
        w.edit(vec![set("souls:key")], None);
        assert_eq!(w.live.tree().timers(), &had);
        if fired {
            let clear = TimerRec::Clear { timer };
            w.writes(Actor::World, vec![(cr, Body::Timers(vec![clear]))]);
        }
        assert_eq!(facts(&w.undo(&mut ok()).expect("undone")), []);
        assert_eq!(w.live.tree().timers(), &had, "fired: {fired}");
    }
}

// --- A4 ---------------------------------------------------------------------------------------------------------------

#[test]
fn a4_a_refused_undo_changes_nothing() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    w.set(cr, 2, None);
    let unchanged = |w: &W| (w.state(), w.disk(), w.live.version(), w.history.depth());
    let was = unchanged(&w);
    // G2's rule refuses it (a stand-in for G2's guard and judge, #2761).
    let mut g2 = |_: &Replica, _: &[Effect]| {
        Err(Refused {
            op: None,
            name: "edit.would-bury",
            detail: "a stand-in for G2".to_owned(),
        })
    };
    let r = w.undo(&mut g2).expect_err("refused");
    assert_eq!(r.name, "edit.would-bury");
    assert_eq!(unchanged(&w), was, "a refused undo changes nothing");

    println!("G2 stand-in refusal: refused, nothing changed");
}

#[test]
fn a4_a_batch_that_added_a_claim_list_is_undone_to_the_empty_list() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new(KEPT_MOST);
    w.furnish(None);
    let root = w.root;
    let claim = Value::Array(vec![Value::Array(vec![
        Value::Text(Name::new("c:a").expect("a name")),
        Value::Text(Name::new("part:a").expect("a name")),
        Value::Nint(9_999),
        Value::Nint(9_999),
        Value::Uint(10_000),
        Value::Uint(10_000),
    ])]);
    // The first claim adds the root's field; a field T6 cannot unset is set back to what reads as unset.
    w.edit(
        vec![Op::Set {
            node: Ref::Node(root),
            field: F_CLAIMS,
            to: claim,
        }],
        None,
    );
    w.undo(&mut ok()).expect("the claim's batch is undone");
    let tree = w.live.tree();
    let fields = tree
        .node(tree.handle(root).expect("root"))
        .expect("root")
        .fields()
        .clone();
    assert_eq!(fields.get(&F_CLAIMS), Some(&Value::Array(Vec::new())));
    // The older batch behind it is not blocked.
    w.undo(&mut ok()).expect("the furnishing is undone");
    // A field with no unset value has no inverse: it stays, and is named (#10422).
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: 77,
            to: Value::Uint(1),
        }],
        None,
    );
    let r = w.undo(&mut ok()).expect("no inverse");
    assert_eq!(facts(&r), [(cr, Fact::Field(77))]);
    assert_eq!(field(&w, cr, 77), Some(Value::Uint(1)));
    w.undo(&mut ok()).expect("the furnishing is undone");
    // Nor a sky field's number on a thing: its unset is the world root's alone (`sky::unset_on_world`).
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: replica::sky::F_WEATHER_UNTIL,
            to: Value::Uint(1),
        }],
        None,
    );
    let r = w.undo(&mut ok()).expect("no inverse on a thing");
    assert_eq!(
        facts(&r),
        [(cr, Fact::Field(replica::sky::F_WEATHER_UNTIL))]
    );
}

/// #9804: every field the engine keeps on the world's own node, a node's words and the world's words for its kinds, set
/// there for the first time: the edit is undone, the root is as before by the undo's own measure ([`settled`], which
/// leaves out a field at its unset value; that its readers take that value as none is not asked here), the edit before it
/// is undone too, and both are redone. Before, the first `time HH:MM` of a world, its first palette or its first title
/// ended undo for good. Not so for the calendar's and the clock's settings and what the sky's timers write, which a world
/// with a sky holds from its start: there the field stays and is named (#10422). Nor for the two fields only the world
/// writes, which no edit sets.
#[test]
fn i9804_every_field_of_the_world_is_undone_after_it_is_set_for_the_first_time() {
    use replica::edit::claims::{F_CLAIMS, F_DISTRICTS, F_KIND_WORDS, F_ZONES};
    use replica::fields::{On, WORDS, reserved, world_only};
    use replica::mood::{F_FOG, F_GROUND_COLOURS, F_MOOD};
    use replica::who_may::{F_ACCESS, F_OWNER};
    let others = [
        F_MOOD,
        F_GROUND_COLOURS,
        F_FOG,
        F_DISTRICTS,
        F_CLAIMS,
        F_ZONES,
        F_OWNER,
        F_ACCESS,
        F_KIND_WORDS,
    ];
    let words = WORDS.into_iter().filter(|n| *n != 108);
    let fields: BTreeSet<u64> = (reserved().iter().filter(|f| f.on == On::World))
        .map(|f| f.n)
        .chain(others)
        .chain(words)
        .collect();
    let mut from_the_start = Vec::new();
    for field in fields {
        if world_only(field).is_some() {
            continue;
        }
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        let now = |w: &W| reads(w, root);
        let blank = now(&w);
        // Kept as an edit is, past the checks of each field's value: what is asked here is what undo does with it.
        let before = Before::of(w.live.tree(), [root]);
        let (node, to) = (root, Value::Array(vec![Value::Uint(7)]));
        let by = None;
        let part = w.foreign(
            root,
            Change::Set {
                node,
                field,
                to,
                by,
            },
        );
        let (at, actor) = (w.at, w.creator());
        (w.history).record(&before, &w.live, &part, None, When { at, actor });
        let set = now(&w);
        let r = w.undo(&mut ok()).expect("undone");
        match facts(&r)[..] {
            [] => {
                assert_ne!(set, blank, "field {field} counts");
                assert_eq!(now(&w), blank, "field {field}: the root reads as before");
                let r = w.undo(&mut ok());
                assert_eq!(r.err().map(|e| e.name), None, "field {field}: before it");
                w.redo().expect("the edit before it is redone");
                w.redo().expect("and the field");
                assert_eq!(now(&w), set, "field {field} is redone");
            }
            _ => {
                assert_eq!(facts(&r), [(root, Fact::Field(field))]);
                assert_eq!(r.stays[0].why, Why::Never, "field {field}");
                assert_eq!(now(&w), set, "field {field} stays");
                w.undo(&mut ok()).expect("the edit before it");
                from_the_start.push(field);
            }
        }
    }
    let settings = (60..=64).chain(66..=68).chain(70..=79);
    assert_eq!(from_the_start, settings.collect::<Vec<u64>>());
}

/// A crate's entry with a state of every type, each default one that is not the type's nothing where it can be.
const CRATE: &str = r#"{ "kind": "eden:crate", "state": {
    "shut": { "n": 28, "type": "bool", "default": true },
    "count": { "n": 29, "type": "int", "default": -3 },
    "stage": { "n": 30, "type": "enum", "values": ["low", "high"], "default": "low" },
    "letter": { "n": 31, "type": "text", "default": null },
    "rows": { "n": 32, "type": "list", "default": [], "of": { "k": { "type": "int" } } },
    "rests": { "n": 33, "type": "duration", "default": 500 },
    "dries": { "n": 34, "type": "timed", "default": { "value": 9, "per_s": -1, "set_us": 0 } },
    "motto": { "n": 35, "type": "text", "default": "words of its own" },
    "opens": { "n": 36, "type": "schedule", "default": [] } } }"#;

pub(super) fn field(w: &W, node: Id, k: u64) -> Option<Value> {
    let t = w.live.tree();
    let n = t.node(t.handle(node)?)?;
    n.fields().get(&k).cloned()
}

fn first_set(node: Id, field: u64, to: Value) -> Vec<Op> {
    let node = Ref::Node(node);
    vec![Op::Set { node, field, to }]
}

/// #9876: the first value of each state of a thing's kind, of its hours and of a named place's building: the edit is
/// undone to what reads as none, a state's to its default in the kind's entry (which a thing may borrow, by field 27);
/// the edits before it are undone too, and all are redone; and the log gives the same state on a fresh replica. A text
/// that defaults to the kind's own words, a schedule, a field that is no state and one of a kind with no entry stay, and
/// are named (#10422).
#[test]
fn i9876_the_first_value_of_a_state_is_undone_to_its_kinds_default() {
    use replica::schedule::F_HOURS;
    let entries = format!(r#"{{ "souls:crate": {CRATE} }}"#);
    let entries = replica::rules::json::parse(&entries).expect("JSON");
    let text = |t: &str| Value::Text(Name::new(t).expect("a name"));
    let (one, none) = (Value::Uint(1), Value::Uint(0));
    let list = |v: &[Value]| Value::Array(v.to_vec());
    let dries = list(&[Value::Uint(9), Value::Nint(0), none.clone()]);
    let states = [
        (28, none.clone(), one.clone()),
        (29, one.clone(), Value::Nint(2)),
        (30, text("eden:high"), text("eden:low")),
        (31, one.clone(), Value::Map(BTreeMap::new())),
        (32, list(std::slice::from_ref(&one)), list(&[])),
        (33, one.clone(), Value::Uint(500)),
        (34, list(&[none.clone(), none.clone(), one.clone()]), dries),
    ];
    let engines = [
        (F_HOURS, list(&[]), none.clone()),
        (crate::setdown::F_PLACE_IN, list(&[Value::Uint(1)]), none),
    ];
    // The crate itself, and a key by the entry it borrows; first set to another value, and to the default itself.
    let rows = states.iter().chain(&engines);
    let rows = rows.flat_map(|(k, to, none)| [(*k, to, none), (*k, none, none)]);
    for (borrows, (k, to, none)) in rows.flat_map(|r| [(false, r), (true, r)]) {
        let mut w = W::new(KEPT_MOST);
        w.history = History::of(&entries);
        let (room, cr, key, c) = w.furnish(None);
        let (mut node, mut parts) = (cr, vec![c.part]);
        if borrows {
            let of = kind(&w.header, "souls:key");
            let mut op = place(0, &of, Ref::Node(room), spot(7, None));
            if let Op::Place { fields, .. } = &mut op {
                fields.insert(crate::forms::amounts::F_ENTRY, text("souls:crate"));
            }
            let c = w.edit(vec![op], None);
            node = c.names[&0];
            parts.push(c.part);
        }
        let reads = |w: &W| reads(w, node);
        let edits = parts.len();
        assert_eq!(field(&w, node, k), None, "a place writes no state");
        let blank = reads(&w);
        parts.push(w.edit(first_set(node, k, to.clone()), None).part);
        let all = [w.root, room, cr, key, node];
        let set = w.hashes(&all);
        let r = w.undo(&mut ok());
        assert_eq!(r.as_ref().err(), None, "field {k}");
        parts.push(r.expect("undone").part);
        assert_eq!(field(&w, node, k).as_ref(), Some(none), "field {k}");
        assert_eq!(reads(&w), blank, "field {k}: the thing reads as before");
        for _ in 0..edits {
            parts.push(w.undo(&mut ok()).expect("the places are undone").part);
        }
        let start = w.live.tree().handle(room);
        assert!(start.is_none(), "field {k}: undone to the start");
        for _ in 0..=edits {
            parts.push(w.redo().expect("redone").part);
        }
        assert_eq!(w.hashes(&all), set, "field {k} is redone");
        let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
        let mut fresh = Replica::start(&bytes).expect("a replica");
        for p in &parts {
            fresh.apply(p).expect("applied");
        }
        let replayed = state_hash(fresh.tree()).expect("a hash");
        assert_eq!(replayed, w.state(), "field {k}: the log replayed");
    }
    // What has no value that reads as none; and, with no entry for its kind, every state.
    let stays = |entries: &J, k: u64| {
        let mut w = W::new(KEPT_MOST);
        w.history = History::of(entries);
        let (_, cr, _, _) = w.furnish(None);
        w.edit(first_set(cr, k, Value::Uint(1)), None);
        let r = w.undo(&mut ok()).expect("no inverse");
        assert_eq!(facts(&r), [(cr, Fact::Field(k))]);
        w.undo(&mut ok()).expect("the edit before it");
    };
    for k in [35, 36, 37] {
        stays(&entries, k);
    }
    stays(&J::Obj(Vec::new()), 28);
}

/// #10422: an edit that gave a field with no way back, moved the thing and set another: the field stays and is named by
/// every undo of it, the rest goes back and forth, and so does the edit before it. The log replayed is the same world.
#[test]
fn i10422_what_has_no_undo_stays_and_is_named_and_shuts_nothing() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, made) = w.furnish(None);
    let mut parts = vec![made.part];
    let never = [(cr, Fact::Field(77))];
    let old = w.hashes(&[key]);
    parts.push(w.set(key, 9, None).part);
    let (node, at) = (Ref::Node(cr), spot(7, None));
    let mut ops = first_set(cr, 77, Value::Uint(1));
    ops.extend(first_set(cr, FIELD, Value::Uint(4)));
    ops.push(Op::Move { node, at });
    parts.push(w.edit(ops, None).part);
    let set = w.hashes(&[room, cr, key]);
    let x = |w: &W| {
        let t = w.live.tree();
        let n = t.node(t.handle(cr).unwrap()).unwrap();
        n.place().unwrap().position.x
    };
    for round in 0..2 {
        let r = w.undo(&mut ok()).expect("undone");
        assert_eq!(facts(&r), never, "round {round}");
        assert_eq!(r.stays[0].why, Why::Never);
        assert_eq!((x(&w), field(&w, cr, FIELD)), (2, Some(Value::Uint(1))));
        assert_eq!(field(&w, cr, 77), Some(Value::Uint(1)), "it stays");
        parts.push(r.part);
        let r = w.undo(&mut ok()).expect("the one before");
        assert_eq!((facts(&r), w.hashes(&[key])), (vec![], old.clone()));
        parts.push(r.part);
        for _ in 0..2 {
            let r = w.redo().expect("redone");
            assert_eq!(facts(&r), [], "round {round}");
            parts.push(r.part);
        }
        assert_eq!(w.hashes(&[room, cr, key]), set);
    }
    let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
    let mut fresh = Replica::start(&bytes).expect("a replica");
    for p in &parts {
        fresh.apply(p).expect("applied");
    }
    let replayed = state_hash(fresh.tree()).expect("a hash");
    assert_eq!(replayed, w.state(), "the log replayed");
}

/// #10422: the entry a thing borrows for the first time has no way back, and with it stays what the edit gave the thing
/// by it: both are named. Its place goes back, and so do its title, its owner and its hours, there before or not.
#[test]
fn i10422_a_first_borrowed_entry_stays_with_what_came_by_it() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let entry = Value::Text(Name::new("souls:crate").expect("a name"));
    let title = |t: &str| Value::Bytes(t.as_bytes().to_vec());
    let hours = replica::schedule::F_HOURS;
    use replica::who_may::F_OWNER;
    const F_TITLE: u64 = 4;
    let owner = Id::new(Scope([0x50; 16]), 1).expect("an id").to_value();
    let opening = Value::Array(vec![Value::Array([4_000, 2_000].map(Value::Uint).to_vec())]);
    w.edit(first_set(cr, F_TITLE, title("A")), None);
    let mut ops = first_set(cr, F_BORROWS, entry.clone());
    for (k, to) in [
        (F_TITLE, title("B")),
        (F_OWNER, owner),
        (hours, Value::Array(Vec::new())),
        (crate::borders::F_OPENINGS, opening),
        (FIELD, Value::Uint(4)),
        (77, Value::Uint(1)),
    ] {
        ops.extend(first_set(cr, k, to));
    }
    let (node, at) = (Ref::Node(cr), spot(7, None));
    ops.push(Op::Move { node, at });
    w.edit(ops, None);
    let set = w.hashes(&[cr]);
    let stays = [F_BORROWS, 77, FIELD].map(|k| (cr, Fact::Field(k)));
    for round in 0..2 {
        let r = w.undo(&mut ok()).expect("undone");
        let named: BTreeSet<_> = facts(&r).into_iter().collect();
        assert_eq!(named, BTreeSet::from(stays), "round {round}");
        assert!(r.stays.iter().all(|s| s.why == Why::Never), "{:?}", r.stays);
        let of = |k| field(&w, cr, k);
        assert_eq!(of(F_BORROWS).as_ref(), Some(&entry));
        assert_eq!(of(FIELD), Some(Value::Uint(4)), "it goes with it");
        assert_eq!(of(F_TITLE), Some(title("A")));
        let none = Some(Value::Uint(0));
        assert_eq!((of(F_OWNER), of(hours)), (none.clone(), none));
        let no_openings = Some(Value::Array(Vec::new()));
        assert_eq!(of(crate::borders::F_OPENINGS), no_openings);
        let t = w.live.tree();
        let at = t.node(t.handle(cr).unwrap()).unwrap().place();
        assert_eq!(at.unwrap().position.x, 2, "its place goes back");
        assert_eq!(facts(&w.redo().expect("redone")), []);
        assert_eq!(w.hashes(&[cr]), set, "round {round}");
    }
    w.undo(&mut ok()).expect("undone");
    for before in ["its title", "it is placed"] {
        assert_eq!(facts(&w.undo(&mut ok()).expect(before)), [], "{before}");
    }
}

/// #10422: a thing taken away while it was in motion comes back at rest where it was then, and is named so.
#[test]
fn i10422_a_thing_in_motion_comes_back_at_rest_where_it_was() {
    use replica::pose::{HandOff, Owner, Track};
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let pose = spot(9, None).pose(room);
    let linear = Vec3::new(1_000_000, 0, 0);
    w.foreign(
        cr,
        Change::Motion(HandOff {
            node: cr,
            at: w.at,
            from: Owner::Track(Track::Rest),
            to: Owner::Mover,
            pose,
            linear,
            angular: Vec3::ZERO,
        }),
    );
    let node = Ref::Node(cr);
    w.edit(vec![Op::Remove { node }], None);
    let moving = |w: &W| {
        let t = w.live.tree();
        let n = t.node(t.handle(cr).expect("it is back")).unwrap();
        (n.place().unwrap().position, n.moved().is_some())
    };
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!((facts(&r), &r.stopped), (vec![], &vec![cr]));
    assert_eq!(moving(&w), (pose.position, false));
    // Taken away again and back, it is still not in motion as it was before the edit.
    let r = w.redo().expect("redone");
    assert!(r.stopped.is_empty() && facts(&r).is_empty());
    let r = w.undo(&mut ok()).expect("undone again");
    assert_eq!((facts(&r), &r.stopped), (vec![], &vec![cr]));
    assert_eq!(moving(&w), (pose.position, false));
    w.undo(&mut ok()).expect("the one before");
}

/// #10422: taking away a thing that holds as many as one edit may take, each joined to the next, is undone: what an undo
/// writes for the links is no second count of the things.
#[test]
#[allow(clippy::disallowed_methods)] // it prints how long the undo takes: the wall-clock rule binds the engine
fn i10422_a_removal_as_large_as_an_edit_may_be_is_undone() {
    const MANY: usize = 2_500;
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let kind = kind(&w.header, "souls:key");
    let ids: Vec<Id> = (0..2 * MANY).map(|_| w.minter.mint().unwrap()).collect();
    let (things, links) = ids.split_at(MANY);
    let one = |change| ChangeRec {
        change,
        rest: Rest::new(),
    };
    let made = things.iter().enumerate().map(|(k, id)| {
        one(Change::Create {
            node: *id,
            kind: kind.clone(),
            pose: spot(k as i64, None).pose(room),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        })
    });
    let mut bodies = vec![(room, Body::Changes(made.collect()))];
    bodies.extend(things.iter().zip(links).map(|(id, link)| {
        let join = Change::Link {
            link: *link,
            ty: Name::new("souls:near").expect("a name"),
            ends: [*id, cr],
            owner: End::First,
            audience: Audience::Everyone,
        };
        (*id, Body::Changes(vec![one(join)]))
    }));
    w.writes(Actor::World, bodies);
    let all: Vec<Id> = [room, cr].iter().chain(things).copied().collect();
    let old = w.hashes(&all);
    let node = Ref::Node(room);
    w.edit(vec![Op::Remove { node }], None);
    let from = std::time::Instant::now();
    let r = w.undo(&mut ok()).expect("undone");
    println!(
        "{MANY} things and as many links back in {:?}",
        from.elapsed()
    );
    assert_eq!(facts(&r), []);
    assert!(w.hashes(&all) == old, "each is back with its link");
    let tree = w.live.tree();
    assert!(links.iter().all(|link| tree.link(*link).is_some()));
}

/// #9876: a state somebody else changed after a creator's first set of it stays as they left it, and so does nothing else
/// of the thing: another state, or one that was set to its default since, is no matter of the undo's.
#[test]
fn i9876_a_state_another_writer_changed_since_stays() {
    let entries = format!(r#"{{ "souls:crate": {CRATE} }}"#);
    let entries = replica::rules::json::parse(&entries).expect("JSON");
    let mut w = W::new(KEPT_MOST);
    w.history = History::of(&entries);
    let (_, cr, _, _) = w.furnish(None);
    w.edit(first_set(cr, 28, Value::Uint(0)), None);
    w.sets(cr, 28, Value::Uint(5));
    let before = w.state();
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!(facts(&r), [(cr, Fact::Field(28))]);
    assert_eq!(w.state(), before, "what somebody left stays");
    // As the edit left it again.
    let mut w = W::new(KEPT_MOST);
    w.history = History::of(&entries);
    let (_, cr, _, _) = w.furnish(None);
    w.edit(first_set(cr, 28, Value::Uint(0)), None);
    for to in [1, 0] {
        w.sets(cr, 28, Value::Uint(to));
    }
    let r = w.undo(&mut ok()).expect("as the edit left it again");
    assert_eq!(facts(&r), []);
    // Another state of the thing, by a Soul.
    w.redo().expect("redone");
    w.sets(cr, 33, Value::Uint(1));
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!(facts(&r), []);
    assert_eq!(field(&w, cr, 33), Some(Value::Uint(1)));
    let r = w.redo().expect("and redone");
    assert_eq!(
        (facts(&r), field(&w, cr, 28)),
        (vec![], Some(Value::Uint(0)))
    );
}

/// #9876: of every state in `content/kinds`, only a schedule has no value an undo can give back.
#[test]
fn i9876_every_state_of_the_library_but_a_schedule_has_a_value_that_reads_as_none() {
    let mut dirs =
        vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds")];
    let (mut states, mut without) = (0, Vec::new());
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(dir).expect("a folder") {
            let path = f.expect("a file").path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("text");
            let entry = replica::rules::json::parse(&text).expect("JSON");
            let held = unset::defaults(&entry);
            for (_, f) in entry.get("state").and_then(J::obj).unwrap_or(&[]) {
                let Some(J::Int(n)) = f.get("n") else {
                    panic!("a number: {}", path.display())
                };
                states += 1;
                if !held.contains_key(&u64::try_from(*n).expect("a field")) {
                    without.push(f.get("type").and_then(J::str).expect("a type").to_owned());
                }
            }
        }
    }
    println!(
        "{states} states, {} with no value that reads as none",
        without.len()
    );
    assert!(states > 600, "the library was read: {states}");
    assert_eq!(without, vec!["schedule"; without.len()]);
}

/// Two edits on the world's root, the newest a weather with Lightning (fields 65 and 69 added): undoing it leaves
/// their unset values, and those are never a later change. So the older edit is undone too, and both are redone in
/// order (#5177's review). Each step's root hash is the one before or after its batch, unset values counted as absent.
#[test]
fn a4_an_unset_value_an_undo_left_does_not_block_the_next_undo_or_the_redos() {
    use replica::edit::claims::F_CLAIMS;
    use replica::sky::{F_STRIKE, F_WEATHER_UNTIL};
    let mut w = W::new(KEPT_MOST);
    w.furnish(None);
    let root = w.root;
    let root_now = |w: &W| reads(w, root);
    let blank = root_now(&w);
    w.edit(vec![root_claim(root)], None);
    let claimed = root_now(&w);
    w.edit(lightning(root), None);
    let stormy = root_now(&w);
    w.undo(&mut ok()).expect("the weather is undone");
    let tree = w.live.tree();
    let fields = tree
        .node(tree.handle(root).expect("root"))
        .expect("root")
        .fields()
        .clone();
    assert_eq!(
        fields.get(&F_WEATHER_UNTIL),
        Some(&Value::Uint(0)),
        "an unset end"
    );
    assert_eq!(
        fields.get(&F_STRIKE),
        Some(&Value::Array(Vec::new())),
        "an unset strike"
    );
    assert_eq!(root_now(&w), claimed);
    w.undo(&mut ok())
        .expect("and the claim behind it, though the weather's unset values are new");
    assert_eq!(root_now(&w), blank);
    let tree = w.live.tree();
    let fields = tree
        .node(tree.handle(root).expect("root"))
        .expect("root")
        .fields()
        .clone();
    assert_eq!(fields.get(&F_CLAIMS), Some(&Value::Array(Vec::new())));
    w.redo().expect("the claim is redone");
    assert_eq!(root_now(&w), claimed);
    w.redo().expect("and the weather");
    assert_eq!(root_now(&w), stormy);
    assert_eq!(w.history.depth(), (3, 0));
    println!(
        "claim, weather with Lightning, undo, undo, redo, redo: each admitted, root hashes as before and after"
    );
}

/// What another writer did since stays, an unset value included: their clearing of the claim. Their strike on the field the
/// first undo left unset and their palette are no matter of the claim's undo, which takes the claim back.
#[test]
fn a4_another_writers_change_after_an_unset_stays_and_shuts_nothing() {
    use replica::edit::claims::F_CLAIMS;
    use replica::sky::{F_PALETTE, F_STRIKE};
    let none = || Value::Array(Vec::new());
    let theirs = Value::Array(vec![Value::Uint(9)]);
    let strike = Value::Array(vec![Value::Uint(5), Value::Uint(5), Value::Uint(0)]);
    for (field, to) in [
        (F_CLAIMS, theirs),
        (F_STRIKE, strike),
        (F_PALETTE, Value::Uint(7)),
    ] {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        w.edit(vec![root_claim(root)], None);
        w.edit(lightning(root), None);
        w.undo(&mut ok()).expect("the weather is undone");
        w.sets(root, field, to.clone());
        let r = w.undo(&mut ok()).expect("and the claim");
        assert_eq!(w.on_root(field), Some(to), "field {field}");
        if field == F_CLAIMS {
            assert_eq!(facts(&r), [(root, Fact::Field(field))]);
        } else {
            assert_eq!((facts(&r), w.on_root(F_CLAIMS)), (vec![], Some(none())));
        }
        w.undo(&mut ok()).expect("and what was before them");
    }
}

/// #5453: a part laid back where it lay has its origin `[]`: the undo of its placing takes it away.
#[test]
fn a4_a_part_laid_back_at_its_origin_does_not_block_an_undo() {
    use crate::activity::carry::F_ORIGIN;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    w.sets(cr, F_ORIGIN, Value::Array(Vec::new()));
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!((facts(&r), w.hashes(&[cr])), (vec![], vec![None]));
}

/// What the world alone writes of a load left up, held (#9464) or in the air (#9493), is no change to what a creator did:
/// a thing moved while it said so goes back where it was, though the world emptied the field after the move.
#[test]
fn a4_what_the_world_says_of_a_load_left_up_does_not_block_an_undo() {
    use crate::activity::carry::{F_LEFT_HELD, F_LEFT_IN_AIR};
    let left = Value::Array(vec![Value::Uint(1), Value::Uint(2)]);
    for field in [F_LEFT_HELD, F_LEFT_IN_AIR] {
        let mut w = W::new(KEPT_MOST);
        let (_, cr, _, _) = w.furnish(None);
        let says = |to: Value| Change::Set {
            node: cr,
            field,
            to,
            by: None,
        };
        let at = |w: &W| {
            let tree = w.live.tree();
            tree.node(tree.handle(cr)?)?.place().map(|p| p.position)
        };
        w.foreign(cr, says(left.clone()));
        let was = at(&w);
        w.edit(
            vec![Op::Move {
                node: Ref::Node(cr),
                at: spot(5, None),
            }],
            None,
        );
        assert_ne!(at(&w), was);
        w.foreign(cr, says(Value::Array(Vec::new())));
        let r = w.undo(&mut ok());
        assert_eq!(r.err().map(|e| e.name), None, "field {field}");
        assert_eq!(at(&w), was, "field {field}");
    }
}

/// The facts of the sky a fire of each timer writes on the root, with its next one at `next`.
fn light_facts(light: u64, next: u64) -> Vec<(u64, Value)> {
    use replica::sky::{F_LIGHT, F_LIGHT_NEXT};
    vec![
        (F_LIGHT, Value::Uint(light)),
        (F_LIGHT_NEXT, Value::Uint(next)),
    ]
}
fn day_facts(day: u64, next: u64) -> Vec<(u64, Value)> {
    use replica::sky::{F_DATE, F_DAY_NEXT, F_WEEKDAY};
    vec![
        (F_DATE, Value::Uint(day)),
        (F_WEEKDAY, Value::Uint(day)),
        (F_DAY_NEXT, Value::Uint(next)),
    ]
}
fn weather_facts(kind: u64, next: u64) -> Vec<(u64, Value)> {
    use replica::sky::{F_CLOUD, F_RAIN, F_WEATHER, F_WEATHER_NEXT, F_WIND};
    let levels = [F_WEATHER, F_CLOUD, F_RAIN, F_WIND].map(|k| (k, Value::Uint(kind)));
    let next = (F_WEATHER_NEXT, Value::Uint(next));
    levels.into_iter().chain([next]).collect()
}

/// A creator's weather `kind` until `until`, as the world commits it: its facts, the next change at its end.
fn weather(root: Id, kind: u64, until: u64) -> Vec<Op> {
    let end = (replica::sky::F_WEATHER_UNTIL, Value::Uint(until));
    (weather_facts(kind, until).into_iter().chain([end]))
        .map(|(field, to)| Op::Set {
            node: Ref::Node(root),
            field,
            to,
        })
        .collect()
}

impl W {
    /// A timer of the sky fires: the world writes `facts` on its root.
    fn fires(&mut self, facts: Vec<(u64, Value)>) {
        let node = self.root;
        for (field, to) in facts {
            let by = None;
            self.foreign(
                node,
                Change::Set {
                    node,
                    field,
                    to,
                    by,
                },
            );
        }
    }

    /// The field `k` of the root.
    fn on_root(&self, k: u64) -> Option<Value> {
        let tree = self.live.tree();
        tree.node(tree.root())?.fields().get(&k).cloned()
    }

    /// Whether the root holds `facts`.
    fn holds(&self, facts: Vec<(u64, Value)>) -> bool {
        facts.into_iter().all(|(k, v)| self.on_root(k) == Some(v))
    }
}

/// #9771: a claim is a field of the world's root, where the light, the day and the weather are written each time they
/// change. Its undo and its redo go through after any of them, and leave the sky as it is.
#[test]
fn i9771_the_skys_timers_do_not_block_the_undo_of_an_edit_on_the_root() {
    use replica::edit::claims::F_CLAIMS;
    for facts in [light_facts, day_facts, weather_facts] {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        for of in [light_facts, day_facts, weather_facts] {
            w.fires(of(1, 5_000));
        }
        w.edit(vec![root_claim(root)], None);
        let claimed = w.on_root(F_CLAIMS);
        w.fires(facts(2, 900_000));
        let r = w.undo(&mut ok()).expect("the claim is undone");
        assert!(!r.weather_stays, "the claim set no weather");
        assert_eq!(w.on_root(F_CLAIMS), Some(Value::Array(Vec::new())));
        assert!(
            w.holds(facts(2, 900_000)),
            "the sky is as the timer left it"
        );
        w.fires(facts(3, 1_800_000));
        w.redo().expect("and redone");
        assert_eq!(w.on_root(F_CLAIMS), claimed);
        assert!(w.holds(facts(3, 1_800_000)));
    }
}

/// #9771: a creator's weather ends by itself. While it holds, its undo gives back the weather before it. Once it has
/// ended and the timer has written the world's own, an undo takes back the rest of the edit (its strike), leaves the
/// weather of now and says so, and the edits before it are undone and redone as ever.
#[test]
fn i9771_a_creators_weather_that_ended_stays_and_the_edits_before_it_are_undone() {
    use replica::edit::claims::F_CLAIMS;
    use replica::sky::{F_STRIKE, F_WEATHER_UNTIL};
    let unset = || Some(Value::Array(Vec::new()));
    let start = || {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        w.fires(weather_facts(1, 900_000));
        w.edit(vec![root_claim(root)], None);
        let mut storm = weather(root, 9, 100_000);
        storm.push(lightning(root).remove(1));
        w.edit(storm, None);
        assert!(w.holds(weather_facts(9, 100_000)));
        w
    };
    // while it holds, though the light has changed meanwhile
    let mut w = start();
    w.fires(light_facts(2, 900_000));
    let r = w.undo(&mut ok()).expect("the storm is undone");
    assert!(!r.weather_stays);
    assert!(
        w.holds(weather_facts(1, 900_000)),
        "the weather before the storm is back"
    );
    assert_eq!(w.on_root(F_STRIKE), unset());
    // and the redo gives it back while it still has time, though the timer has changed the weather since the undo
    w.at = 50_000;
    w.fires(weather_facts(2, 900_000));
    assert!(!w.redo().expect("the storm is redone").weather_stays);
    assert!(w.holds(weather_facts(9, 100_000)), "the storm is back");
    // ended by itself
    let mut w = start();
    let claimed = w.on_root(F_CLAIMS);
    w.at = 200_000;
    w.fires(weather_facts(2, 900_000));
    let r = w.undo(&mut ok()).expect("the storm's edit is undone");
    assert!(r.weather_stays, "and says that the weather stays");
    assert!(w.holds(weather_facts(2, 900_000)), "the weather of now");
    assert_eq!(w.on_root(F_STRIKE), unset(), "its strike is taken back");
    assert_eq!(w.on_root(F_WEATHER_UNTIL), Some(Value::Uint(0)));
    let r = w.undo(&mut ok()).expect("then the claim before it");
    assert!(!r.weather_stays);
    assert_eq!(w.on_root(F_CLAIMS), unset());
    w.redo().expect("the claim is redone");
    assert_eq!(w.on_root(F_CLAIMS), claimed);
    w.redo().expect("and the storm's edit, its end long past");
    assert!(w.holds(weather_facts(2, 900_000)), "the weather of now");
    assert_ne!(w.on_root(F_STRIKE), unset());
    w.undo(&mut ok()).expect("which is undone again");
    assert_eq!(w.on_root(F_STRIKE), unset());
}

/// #9771: two weathers in a row, both ended: each is undone, and so is the claim before them. And one that ended while
/// the longer one before it still has time: its undo gives that one back.
#[test]
fn i9771_undo_twice_across_weathers_that_ended() {
    use replica::edit::claims::F_CLAIMS;
    use replica::sky::F_WEATHER_UNTIL;
    for (first, now, back) in [
        (100_000, 700_000, None),
        (500_000, 400_000, Some(weather_facts(8, 500_000))),
    ] {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        w.fires(weather_facts(1, 900_000));
        w.edit(vec![root_claim(root)], None);
        w.edit(weather(root, 8, first), None);
        w.edit(weather(root, 9, 300_000), None);
        w.at = now;
        w.fires(weather_facts(2, 900_000));
        let r = w.undo(&mut ok()).expect("the newer weather");
        assert_eq!(r.weather_stays, back.is_none());
        assert!(w.holds(back.clone().unwrap_or(weather_facts(2, 900_000))));
        assert_eq!(w.on_root(F_WEATHER_UNTIL), Some(Value::Uint(first)));
        let r = w.undo(&mut ok()).expect("the older weather");
        assert_eq!(r.weather_stays, back.is_none());
        w.undo(&mut ok()).expect("and the claim before them");
        assert_eq!(w.on_root(F_CLAIMS), Some(Value::Array(Vec::new())));
    }
}

/// #11569: a weather that stays takes the place of another that stays, and says that it has no fog: undone, the weather
/// before it is back with its fog, and that one undone the fog is gone too.
#[test]
fn i11569_a_fog_comes_back_with_its_weather_and_goes_with_it() {
    use replica::mood::F_FOG;
    let mut w = W::new(KEPT_MOST);
    w.furnish(None);
    w.fires(weather_facts(1, 900_000));
    let (root, until) = (w.root, 9_000_000);
    let fog = Value::Array(vec![Value::Uint(70), Value::Uint(until)]);
    let none = Value::Array(Vec::new());
    let set = |w: &mut W, kind: u64, fog: &Value| {
        let mut ops = weather(root, kind, until);
        ops.push(Op::Set {
            node: Ref::Node(root),
            field: F_FOG,
            to: fog.clone(),
        });
        w.edit(ops, None);
    };
    set(&mut w, 2, &fog);
    set(&mut w, 3, &none);
    assert_eq!(w.on_root(F_FOG), Some(none.clone()));
    w.undo(&mut ok()).expect("the weather with none");
    assert!(w.holds(weather_facts(2, until)));
    assert_eq!(w.on_root(F_FOG), Some(fog));
    w.undo(&mut ok()).expect("the weather with a fog");
    assert!(w.holds(weather_facts(1, 900_000)));
    assert_eq!(w.on_root(F_FOG), Some(none));
}

/// #9771: a creator's weather that comes back comes back whole, also the facts it shares with the weather it replaced,
/// which the timer has written since: a fog redone after the weather has turned to rain has no rain; an hour's storm is
/// back after a short one over it has ended, and is undone in turn; and a weather held by its end alone (Lightning).
#[test]
fn i9771_a_creators_weather_that_comes_back_comes_back_whole() {
    use replica::sky::{F_CLOUD, F_RAIN, F_WEATHER, F_WEATHER_NEXT, F_WEATHER_UNTIL, F_WIND};
    let facts = |[kind, cloud, rain, wind, next]: [u64; 5]| -> Vec<(u64, Value)> {
        [F_WEATHER, F_CLOUD, F_RAIN, F_WIND, F_WEATHER_NEXT]
            .into_iter()
            .zip([kind, cloud, rain, wind, next].map(Value::Uint))
            .collect()
    };
    let clear = facts([1, 10, 0, 10, 900_000]);
    let rain = facts([3, 90, 60, 30, 9_000_000]);
    let set = |w: &mut W, [kind, cloud, rain, wind]: [u64; 4], until: u64| {
        let node = Ref::Node(w.root);
        let end = (F_WEATHER_UNTIL, Value::Uint(until));
        let all = facts([kind, cloud, rain, wind, until]);
        let ops = all
            .into_iter()
            .chain([end])
            .map(|(field, to)| Op::Set { node, field, to });
        w.edit(ops.collect(), None);
    };
    let start = || {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        w.fires(clear.clone());
        w
    };
    // a fog over a clear sky, neither with rain
    let mut w = start();
    set(&mut w, [2, 60, 0, 5], 300_000);
    w.undo(&mut ok()).expect("the fog is undone");
    w.at = 50_000;
    w.fires(rain.clone());
    assert!(!w.redo().expect("and redone").weather_stays);
    assert!(w.holds(facts([2, 60, 0, 5, 300_000])), "a fog with no rain");
    w.undo(&mut ok()).expect("and undone again");
    assert!(w.holds(rain.clone()), "the weather before it was redone");
    // the same storm twice, the shorter one last
    let mut w = start();
    set(&mut w, [4, 95, 80, 70], 3_600_000);
    set(&mut w, [4, 95, 80, 70], 300_000);
    w.at = 400_000;
    w.fires(rain.clone());
    assert!(!w.undo(&mut ok()).expect("the short storm").weather_stays);
    assert!(w.holds(facts([4, 95, 80, 70, 3_600_000])), "the long one");
    assert_eq!(w.on_root(F_WEATHER_UNTIL), Some(Value::Uint(3_600_000)));
    w.undo(&mut ok()).expect("the long storm is undone");
    assert!(w.holds(clear.clone()));
    // the end alone, over a clear sky
    let mut w = start();
    let root = w.root;
    w.edit(lightning(root), None);
    w.undo(&mut ok()).expect("the lightning is undone");
    w.at = 50_000;
    w.fires(rain.clone());
    w.redo().expect("and redone");
    assert!(w.holds(clear.clone()), "the weather it held");
    w.fires(rain.clone());
    let r = w.undo(&mut ok()).expect("undone");
    assert!(!r.stays.is_empty(), "the weather, while it is held");
    assert!(w.holds(rain.clone()), "stays as somebody else set it");
}

/// #9771: a weather somebody else set since is no timer's: it stays, whether it holds or has ended, and whether or not the
/// creator's own has, and the undo says so.
#[test]
fn i9771_a_weather_somebody_else_set_since_stays() {
    use replica::sky::F_WEATHER_UNTIL;
    let ends = |until| vec![(F_WEATHER_UNTIL, Value::Uint(until))];
    for (what, theirs, now) in [
        (
            "another's, which holds",
            [weather_facts(7, 800_000), ends(800_000)].concat(),
            200_000,
        ),
        (
            "another's, which has ended",
            [weather_facts(2, 900_000), ends(150_000)].concat(),
            200_000,
        ),
        (
            "the weather alone, while the creator's holds",
            weather_facts(7, 800_000),
            50_000,
        ),
    ] {
        let mut w = W::new(KEPT_MOST);
        w.furnish(None);
        let root = w.root;
        w.fires(weather_facts(1, 900_000));
        w.edit(vec![root_claim(root)], None);
        w.edit(weather(root, 9, 100_000), None);
        w.at = now;
        w.fires(theirs.clone());
        let r = w.undo(&mut ok()).expect(what);
        let of_the_world = r.stays.iter().all(|s| s.thing == root);
        assert!(of_the_world && !r.stays.is_empty(), "{what}: {:?}", r.stays);
        assert!(!r.weather_stays && w.holds(theirs), "{what}: it stays");
        let r = w.undo(&mut ok()).expect("and the claim before it");
        assert_eq!(facts(&r), []);
        let none = Value::Array(Vec::new());
        assert_eq!(w.on_root(replica::edit::claims::F_CLAIMS), Some(none));
    }
}

fn root_claim(root: Id) -> Op {
    Op::Set {
        node: Ref::Node(root),
        field: replica::edit::claims::F_CLAIMS,
        to: Value::Array(vec![Value::Array(vec![
            Value::Text(Name::new("c:a").expect("a name")),
            Value::Text(Name::new("part:a").expect("a name")),
            Value::Nint(9_999),
            Value::Nint(9_999),
            Value::Uint(10_000),
            Value::Uint(10_000),
        ])]),
    }
}

/// The panel's Lightning on the root: a creator's weather end and a strike, both fields new.
fn lightning(root: Id) -> Vec<Op> {
    use replica::sky::{F_STRIKE, F_WEATHER_UNTIL};
    vec![
        Op::Set {
            node: Ref::Node(root),
            field: F_WEATHER_UNTIL,
            to: Value::Uint(40_000_000),
        },
        Op::Set {
            node: Ref::Node(root),
            field: F_STRIKE,
            to: Value::Array(vec![Value::Uint(1), Value::Uint(2), Value::Uint(0)]),
        },
    ]
}

/// #11553: how weathered a thing is is undone to what it was before, and the first time to neither.
#[test]
fn i11553_undoing_how_weathered_a_thing_is_gives_back_what_it_was() {
    use replica::weathered::F_WORN;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let says = |v: &[u64]| Value::Array(v.iter().map(|n| Value::Uint(*n)).collect());
    let held = |w: &W| {
        let tree = w.live.tree();
        let node = tree.node(tree.handle(cr).expect("the crate"));
        node.expect("the crate").fields().get(&F_WORN).cloned()
    };
    for to in [[30, 0], [90, 60]] {
        let (node, to) = (Ref::Node(cr), says(&to));
        w.edit(
            vec![Op::Set {
                node,
                field: F_WORN,
                to,
            }],
            None,
        );
    }
    assert_eq!(held(&w), Some(says(&[90, 60])));
    w.undo(&mut ok()).expect("the second is undone");
    assert_eq!(held(&w), Some(says(&[30, 0])));
    w.undo(&mut ok()).expect("and the first");
    assert_eq!(held(&w), Some(says(&[])), "neither");
}

/// #11801: the numbers a thing is drawn by, given it for the first time with other boxes, as a library house whose
/// window was made wider: one undo gives back both, one redo the others.
#[test]
fn i11801_the_numbers_a_thing_is_drawn_by_are_undone_with_its_boxes() {
    use replica::edit::claims::F_PARAMS;
    const F_SOLIDS: u64 = 12;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let held = |w: &W| {
        let tree = w.live.tree();
        let node = tree.node(tree.handle(cr).expect("the crate"));
        let fields = node.expect("the crate").fields();
        [F_PARAMS, F_SOLIDS].map(|k| fields.get(&k).cloned())
    };
    let set = |field, to| {
        let node = Ref::Node(cr);
        Op::Set { node, field, to }
    };
    let boxes = |wide: u64| {
        let row = [0, 0, wide, 100, 0, 0, 300].map(Value::Uint).to_vec();
        Value::Array(vec![Value::Array(row)])
    };
    w.edit(vec![set(F_SOLIDS, boxes(100))], None);
    assert_eq!(held(&w), [None, Some(boxes(100))]);
    let says = Value::Bytes(br#"{"openings":[{"id":"window-1","width":1.7}]}"#.to_vec());
    w.edit(
        vec![set(F_PARAMS, says.clone()), set(F_SOLIDS, boxes(200))],
        None,
    );
    let (none, wide) = (Value::Bytes(b"{}".to_vec()), [says, boxes(200)].map(Some));
    let r = w.undo(&mut ok()).expect("undone");
    assert!(r.stays.is_empty(), "nothing stays");
    assert_eq!(held(&w), [Some(none), Some(boxes(100))]);
    w.redo().expect("redone");
    assert_eq!(held(&w), wide);
}

/// 0.134 R4: a recolour is undone to the colour before it, and the first one to no tint (the empty list); redo gives
/// the colour back.
#[test]
fn r4_undoing_a_recolour_gives_back_the_colour_before_it_and_the_first_one_none() {
    use replica::tint::F_TINT;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let tint = |rows: &[(&str, u64)]| {
        Value::Array(
            rows.iter()
                .map(|(p, c)| {
                    Value::Array(vec![
                        Value::Text(Name::new(p).expect("a name")),
                        Value::Uint(*c),
                    ])
                })
                .collect(),
        )
    };
    let held = |w: &W| {
        let tree = w.live.tree();
        tree.node(tree.handle(cr).expect("the crate"))
            .expect("the crate")
            .fields()
            .get(&F_TINT)
            .cloned()
    };
    let recolour = |w: &mut W, to: Value| {
        w.edit(
            vec![Op::Set {
                node: Ref::Node(cr),
                field: F_TINT,
                to,
            }],
            None,
        )
    };
    let red = tint(&[("tint:whole", 0xff0000)]);
    let red_leg = tint(&[("tint:whole", 0xff0000), ("part:leg", 0x0000ff)]);
    recolour(&mut w, red.clone());
    recolour(&mut w, red_leg.clone());
    assert_eq!(held(&w), Some(red_leg.clone()));
    w.undo(&mut ok()).expect("the leg colour is undone");
    assert_eq!(held(&w), Some(red.clone()), "the colour before it");
    w.undo(&mut ok()).expect("the first recolour is undone");
    assert_eq!(held(&w), Some(tint(&[])), "no tint: the empty list");
    w.redo().expect("redone");
    assert_eq!(held(&w), Some(red));
}

// --- A5 ---------------------------------------------------------------------------------------------------------------

#[test]
fn a5_rewinding_to_a_step_undoes_later_batches_newest_first_and_stops_at_the_first_refusal() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(Some("frame"));
    let ids = [room, cr, key];
    let at_frame = w.hashes(&ids);
    let walls = w.set(cr, 2, Some("walls"));
    let roof = w.set(cr, 3, Some("roof"));
    let paint = w.set(key, 9, Some("paint"));
    let step = Step {
        build: "house".to_owned(),
        name: "frame".to_owned(),
    };
    let actor = w.creator();
    let r = w
        .history
        .rewind(&mut w.live, &w.world, actor, &step, 50_000, &mut ok())
        .expect("rewound");
    assert_eq!(r.stopped, None);
    assert_eq!(
        r.parts.iter().map(|p| p.reverses).collect::<Vec<_>>(),
        vec![first(&paint.part), first(&roof.part), first(&walls.part)],
        "newest first"
    );
    assert_eq!(w.hashes(&ids), at_frame);
    assert_eq!(w.history.depth(), (1, 3));

    // One that is refused stops the rewind there; what somebody changed since stays, and stops nothing.
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(Some("frame"));
    w.set(cr, 2, Some("walls"));
    w.sets(cr, FIELD, Value::Uint(7));
    let h = w.header.clone();
    let crate_ = place(0, &kind(&h, "souls:crate"), Ref::Node(room), spot(-4, None));
    let roof = w.edit(vec![crate_], Some("roof"));
    let paint = w.set(key, 9, Some("paint"));
    let actor = w.creator();
    let mut left = 2;
    let mut rule = |_: &Replica, _: &[Effect]| {
        left -= 1;
        match left {
            0.. => Ok(()),
            _ => Err(Refused {
                op: None,
                name: "edit.would-bury",
                detail: "a stand-in for G2".to_owned(),
            }),
        }
    };
    let rewind = |w: &mut W, rule: Rule<'_>| {
        w.history
            .rewind(&mut w.live, &w.world, actor, &step, 60_000, rule)
            .expect("rewound")
    };
    let r = rewind(&mut w, &mut rule);
    assert_eq!(
        r.parts.iter().map(|p| p.reverses).collect::<Vec<_>>(),
        vec![first(&paint.part), first(&roof.part)]
    );
    assert_eq!(r.stopped.as_ref().map(|s| s.name), Some("edit.would-bury"));
    assert_eq!(w.history.depth(), (2, 2));
    let r = rewind(&mut w, &mut ok());
    assert_eq!((r.parts.len(), r.stopped), (1, None));
    assert_eq!(facts(&r.parts[0]), [(cr, Fact::Field(FIELD))]);
    println!(
        "rewind to frame: 3 undone newest first; stopped by a refusal; past what was changed since"
    );
}

/// #10099: when the creator's edits are all from before the start, an undo and a redo say so; the edits since the start
/// are undone and redone as ever, and to a creator who never edited there is nothing, as before.
#[test]
fn i10099_a_creator_who_edited_before_the_start_is_told_so() {
    for earlier in [false, true] {
        let mut w = W::new(usize::MAX);
        let (_, cr, _, _) = w.furnish(None);
        let Actor::Creator(id) = w.creator() else {
            panic!("a creator")
        };
        let before = BTreeSet::from_iter(earlier.then_some(id));
        w.history = History::default().after(before);
        let name = |w: &mut W, redo: bool| {
            let r = match redo {
                false => w.undo(&mut ok()),
                true => w.redo(),
            };
            r.map(|_| ()).map_err(|e| e.name)
        };
        let (undo, redo) = match earlier {
            false => (Err("undo.nothing"), Err("undo.nothing-to-redo")),
            true => (Err(BEFORE_START), Err(BEFORE_START)),
        };
        assert_eq!((name(&mut w, false), name(&mut w, true)), (undo, redo));
        w.set(cr, 2, None);
        assert_eq!(name(&mut w, true), Err("undo.nothing-to-redo"));
        assert_eq!((name(&mut w, false), name(&mut w, false)), (Ok(()), undo));
        assert_eq!(name(&mut w, true), Ok(()));
    }
    assert!(BEFORE_START_SAYS.len() <= replica::intents::DETAIL_MOST);
}

impl W {
    /// `f` with an operator of the site as the one who edits ([`replica::operator`]).
    fn as_operator<T>(&mut self, f: impl FnOnce(&mut W) -> T) -> T {
        let id = Id::new(Scope([0x0e; 16]), replica::operator::OPERATORS + 4).expect("an id");
        let creator = std::mem::replace(&mut self.world.creator, id);
        let out = f(self);
        self.world.creator = creator;
        out
    }
}

/// An undo and a redo with no name are of the asker's own newest edit, whatever the other side did since; and a new edit
/// clears its own side's redo alone.
#[test]
fn the_creator_and_an_operator_each_undo_and_redo_their_own() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(None);
    let read = |w: &W| [cr, key].map(|id| field(w, id, FIELD));
    let are = |a: u64, b: u64| [a, b].map(|n| Some(Value::Uint(n)));
    w.set(cr, 2, None);
    w.as_operator(|w| w.set(key, 9, None));
    assert_eq!(read(&w), are(2, 9));
    let r = w.undo(&mut ok()).expect("the creator's own");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(read(&w), are(1, 9), "the operator's stands");
    w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    assert_eq!(read(&w), are(1, 0));
    // Told whose each was, and by whom it was turned.
    let (told, _) = w.history.told(None, 9);
    let by: Vec<_> = told.iter().map(|e| (e.by, e.turned_by)).collect();
    let creator = Some(w.world.creator);
    let operator = w.as_operator(|w| Some(w.world.creator));
    assert_eq!(
        by,
        [(operator, operator), (creator, creator), (creator, None)]
    );
    // The creator edits on: what the operator undid can still be redone, what the creator undid no more.
    w.set(cr, 4, None);
    assert_eq!(w.redo().unwrap_err().name, "undo.nothing-to-redo");
    w.as_operator(W::redo).expect("its own is still there");
    assert_eq!(read(&w), are(4, 9));
    // Past its own there is nothing for the operator, though the creator's are kept; by name it turns one of those.
    w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    let none = w.as_operator(|w| w.undo(&mut ok())).unwrap_err();
    assert_eq!((none.name, &*none.detail), ("undo.nothing", OTHERS_SAYS));
    let newest = standing(&w)[0];
    w.as_operator(|w| w.undo_of(newest)).expect("by its name");
    assert_eq!(read(&w), are(1, 0));
    // Whoever is given the world is on the creator's side: the newest of the creator before is next, not an operator's.
    w.set(cr, 6, None);
    w.as_operator(|w| w.set(key, 8, None));
    let before = w.world.creator;
    w.world.creator = Id::new(before.scope(), before.counter() + 1).unwrap();
    w.undo(&mut ok()).expect("the creator's before");
    w.world.creator = before;
    assert_eq!(read(&w), are(1, 8));
    // One whose edits are all from before the start is told so, whoever edited since.
    w.history = History::default().after(BTreeSet::from_iter(operator));
    w.set(cr, 2, None);
    let none = w.as_operator(|w| w.undo(&mut ok())).unwrap_err();
    assert_eq!(none.name, BEFORE_START);
}

/// What the other side wrote since stays, for an undo and a redo with no name as for one by name: of an edit of which all
/// stays by that nothing is turned, and it is the next one still, once the other's is gone.
#[test]
fn an_undo_or_redo_past_the_other_sides_edits_leaves_what_they_wrote() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let now = |w: &W| field(w, cr, FIELD);
    let is = |n: u64| Some(Value::Uint(n));
    w.set(cr, 2, None);
    w.as_operator(|w| w.set(cr, 3, None));
    let was = (standing(&w), w.live.version());
    let r = w.undo(&mut ok()).expect("nothing to turn");
    assert_eq!(facts(&r), [(cr, Fact::Field(FIELD))]);
    assert!(r.stands && r.stays[0].why == Why::Edited, "{:?}", r.stays);
    assert_eq!((standing(&w), w.live.version()), was, "it stands as before");
    let named = w.undo_of(was.0[1]).expect("nothing to turn");
    assert!(!named.stands, "asked for by its name");
    w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    w.undo(&mut ok()).expect("and now the creator's");
    assert_eq!(now(&w), is(1));
    // The operator writes something else there, and then again what the undo left: the redo leaves that.
    w.as_operator(|w| w.set(cr, 5, None));
    w.as_operator(|w| w.set(cr, 1, None));
    let r = w.redo().expect("nothing to turn");
    assert_eq!(facts(&r), [(cr, Fact::Field(FIELD))]);
    assert!(r.stands);
    assert_eq!(now(&w), is(1), "the operator's");
    for _ in 0..2 {
        w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    }
    let r = w.redo().expect("redone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(now(&w), is(2));
    // A redo after the other side's redo of an older one is whole: only what was made since holds it.
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    w.as_operator(|w| w.set(cr, 2, None));
    w.set(cr, 3, None);
    w.undo(&mut ok()).expect("the creator's");
    w.as_operator(|w| w.undo(&mut ok()))
        .expect("the operator's");
    w.as_operator(W::redo).expect("the operator's again");
    let r = w.redo().expect("the creator's again");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(3)));
}

/// A rewind to a step goes through its asker's own edits, and never one further for each of the other side's.
#[test]
fn a_rewind_leaves_the_other_sides_edits() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(Some("frame"));
    let walls = w.set(cr, 2, Some("walls"));
    // A step of the same names, of the operator's: not the one to go back to.
    w.as_operator(|w| w.set(key, 9, Some("frame")));
    let roof = w.set(cr, 3, Some("roof"));
    let step = Step {
        build: "house".to_owned(),
        name: "frame".to_owned(),
    };
    let actor = w.creator();
    let r = w
        .history
        .rewind(&mut w.live, &w.world, actor, &step, 50_000, &mut ok())
        .expect("rewound");
    assert_eq!(r.stopped, None);
    let turned: Vec<u64> = r.parts.iter().map(|p| p.reverses).collect();
    assert_eq!(turned, [first(&roof.part), first(&walls.part)]);
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(1)));
    assert_eq!(field(&w, key, FIELD), Some(Value::Uint(9)));
}

/// What a Soul or the world changed holds an edit for good, so it is stepped past whatever the other side did since: an
/// undo, a redo and a rewind each reach the older ones, as they do where nobody else edits.
#[test]
fn what_a_soul_changed_shuts_no_older_edit_while_the_other_side_edits() {
    let world = || {
        let mut w = W::new(KEPT_MOST);
        let (room, cr, key, _) = w.furnish(Some("frame"));
        w.set(key, 4, Some("walls"));
        w.set(cr, 2, Some("roof"));
        (w, room, cr, key)
    };
    let elsewhere = |w: &mut W, room: Id, x: i64| {
        let crate_ = kind(&w.header, "souls:crate");
        let ops = vec![place(7, &crate_, Ref::Node(room), spot(x, None))];
        w.as_operator(|w| w.edit(ops, None));
    };
    let is = |n: u64| Some(Value::Uint(n));
    let (mut w, room, cr, key) = world();
    elsewhere(&mut w, room, 4);
    w.sets(cr, FIELD, Value::Uint(7));
    let r = w.undo(&mut ok()).expect("stepped past");
    assert_eq!(
        (facts(&r), r.stands),
        (vec![(cr, Fact::Field(FIELD))], false)
    );
    w.undo(&mut ok()).expect("the older one");
    assert_eq!([cr, key].map(|id| field(&w, id, FIELD)), [is(7), is(0)]);
    // The same for a redo, whose next is the older one.
    elsewhere(&mut w, room, 6);
    w.sets(key, FIELD, Value::Uint(8));
    let r = w.redo().expect("stepped past");
    assert_eq!(
        (facts(&r), r.stands),
        (vec![(key, Fact::Field(FIELD))], false)
    );
    w.redo().expect("the newer one");
    assert_eq!(w.redo().unwrap_err().name, "undo.nothing-to-redo");
    // And for a rewind.
    let (mut w, room, cr, key) = world();
    elsewhere(&mut w, room, 4);
    w.sets(cr, FIELD, Value::Uint(7));
    let step = Step {
        build: "house".to_owned(),
        name: "frame".to_owned(),
    };
    let actor = w.creator();
    let r = w
        .history
        .rewind(&mut w.live, &w.world, actor, &step, 50_000, &mut ok())
        .expect("rewound");
    assert_eq!((r.parts.len(), r.stopped), (2, None));
    assert_eq!([cr, key].map(|id| field(&w, id, FIELD)), [is(7), is(0)]);
    assert_eq!(standing(&w).len(), 2, "its first step and the operator's");
}

/// A thing of the other side's that is in the way holds an edit as what that side wrote does; one that a Soul or the
/// world put there does not.
#[test]
fn a_thing_of_the_other_sides_holds_an_edit_until_it_is_gone() {
    let mut w = W::new(KEPT_MOST);
    let (room, ..) = w.furnish(None);
    let [crate_, key] = ["souls:crate", "souls:key"].map(|k| kind(&w.header, k));
    let one = |w: &mut W| {
        let ops = vec![place(7, &crate_, Ref::Node(room), spot(4, None))];
        w.edit(ops, None).names[&7]
    };
    let there = |w: &W, id: Id| w.live.tree().handle(id).is_some();
    let holds = one(&mut w);
    let inside = w.as_operator(|w| {
        let ops = vec![place(8, &key, Ref::Node(holds), spot(0, Some(1)))];
        w.edit(ops, None).names[&8]
    });
    let was = (standing(&w), w.live.version());
    let r = w.undo(&mut ok()).expect("nothing to turn");
    assert_eq!((r.stands, r.stays[0].why), (true, Why::Holds(inside)));
    assert_eq!((standing(&w), w.live.version()), was, "it stands as before");
    w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    let r = w.undo(&mut ok()).expect("and now the creator's");
    assert!(!r.stands && !there(&w, holds), "{:?}", r.stays);
    // One that the world put in it and the operator then moved there is the operator's, for as long as that edit stands.
    let holds = one(&mut w);
    let moved = w.puts(holds, "souls:key", spot(0, Some(1)));
    w.as_operator(|w| {
        let there = Op::Move {
            node: Ref::Node(moved),
            at: spot(1, Some(1)),
        };
        w.edit(vec![there], None)
    });
    let r = w.undo(&mut ok()).expect("nothing to turn");
    assert_eq!((r.stands, r.stays[0].why), (true, Why::Holds(moved)));
    w.as_operator(|w| w.undo(&mut ok())).expect("its own");
    let r = w.undo(&mut ok()).expect("stepped past");
    assert_eq!((r.stands, r.stays[0].why), (false, Why::Holds(moved)));
    // One that the world put in it, while an edit of the other side's is the newest of all.
    let holds = one(&mut w);
    w.as_operator(|w| w.set(room, 5, None));
    let inside = w.puts(holds, "souls:key", spot(0, Some(1)));
    let older = standing(&w)[2];
    let r = w.undo(&mut ok()).expect("stepped past");
    assert_eq!((r.stands, r.stays[0].why), (false, Why::Holds(inside)));
    assert!(there(&w, holds));
    assert_eq!(standing(&w)[1], older, "the next one");
}

/// What one side undid and may never do again gives way before the other side's edits, the furthest from being redone
/// first; the asker's own undone ones do not.
#[test]
fn what_one_side_undid_takes_no_room_from_the_others_edits() {
    let run = |limit: usize| {
        let mut w = W::new(limit);
        let (room, cr, key, _) = w.furnish(None);
        let crate_ = kind(&w.header, "souls:crate");
        let one = |n: u64| place(n, &crate_, Ref::Node(room), spot(n as i64, None));
        w.as_operator(|w| {
            w.set(key, 9, None);
            w.edit((4..44).map(one).collect(), None);
            w.undo(&mut ok()).expect("the large one");
            w.undo(&mut ok()).expect("the small one");
        });
        for n in 2..=4 {
            w.set(cr, n, None);
        }
        (w, cr, key)
    };
    let (w, ..) = run(KEPT_MOST);
    assert_eq!((w.history.undone.len(), standing(&w).len()), (2, 4));
    let limit = w.history.kept - 1;
    let (mut w, cr, key) = run(limit);
    assert!(w.history.kept <= limit);
    assert_eq!(standing(&w).len(), 4, "all of the creator's");
    w.as_operator(W::redo).expect("its next one is still there");
    assert_eq!(field(&w, key, FIELD), Some(Value::Uint(9)));
    let none = w.as_operator(W::redo).unwrap_err();
    assert_eq!(none.name, "undo.nothing-to-redo");
    for _ in 0..3 {
        w.undo(&mut ok()).expect("undone");
    }
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(1)));
    for _ in 0..3 {
        w.redo().expect("its own are not cleared for room");
    }
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(4)));
}

/// The names of the edits that can be undone, the newest first.
fn standing(w: &W) -> Vec<u64> {
    w.history.done.iter().rev().map(|b| b.first).collect()
}

/// #10541: the edit an undo or a redo names is turned wherever it is among those kept, and no other; what newer edits
/// wrote stands. Sent again it turns nothing.
#[test]
fn i10541_an_undo_takes_back_the_edit_it_names_and_no_other() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let crate_ = kind(&w.header, "souls:crate");
    let put = |w: &mut W, x: i64| {
        let ops = vec![place(7, &crate_, Ref::Node(room), spot(x, None))];
        w.edit(ops, None).names[&7]
    };
    let town = put(&mut w, 4);
    w.set(cr, 2, None);
    let bench = put(&mut w, 6);
    let [third, second, first, _] = standing(&w)[..] else {
        panic!("four edits")
    };
    let was = (w.hashes(&[cr, bench]), w.live.version());
    let r = w.undo_of(first).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    let there = |w: &W, id: Id| w.live.tree().handle(id).is_some();
    assert!(!there(&w, town));
    assert_eq!(w.hashes(&[cr, bench]), was.0, "the newer edits' things");
    assert_eq!(standing(&w)[..2], [third, second], "which stand");
    // Again, as after an answer that never came; and of a number that no edit has.
    let now = w.live.version();
    for gone in [first, 9_999] {
        assert_eq!(w.undo_of(gone).unwrap_err().name, NOT_KEPT);
    }
    assert_eq!(w.live.version(), now, "and nothing is written");
    // A redo names one of those undone: here the older of two, with the same thing back.
    w.undo_of(third).expect("undone");
    let [town_undone, bench_undone] = [0, 1].map(|i| w.history.undone[i].first);
    assert_eq!(
        w.redo_of(third).unwrap_err().name,
        NOT_KEPT,
        "by its new number"
    );
    w.redo_of(town_undone).expect("redone");
    assert!(there(&w, town) && !there(&w, bench));
    w.redo_of(bench_undone).expect("redone");
    assert_eq!(w.hashes(&[cr, bench]), was.0);
    // With no name it is the newest, as ever.
    w.undo(&mut ok()).expect("undone");
    assert!(there(&w, town) && !there(&w, bench));
}

/// #10541: what a newer edit changed of an older one's things is the newer one's, also where it wrote again what the
/// older one had: it stays, with what it is in, and is named.
#[test]
fn i10541_what_a_newer_edit_changed_stays_when_an_older_one_is_undone() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let crate_ = kind(&w.header, "souls:crate");
    let two = vec![
        place(1, &crate_, Ref::Node(room), spot(4, None)),
        place(2, &crate_, Ref::Node(room), spot(6, None)),
    ];
    let names = w.edit(two, None).names;
    let (painted, plain) = (names[&1], names[&2]);
    let town = standing(&w)[0];
    w.set(painted, 5, None);
    let r = w.undo_of(town).expect("undone");
    assert_eq!(facts(&r), [(painted, Fact::There)]);
    let there = |w: &W, id: Id| w.live.tree().handle(id).is_some();
    assert!(there(&w, painted) && !there(&w, plain));
    assert_eq!(field(&w, painted, FIELD), Some(Value::Uint(5)));
    // 1 to 2, 2 to 3 and 3 to 2 again: the value is what the first left, and yet it is the last's.
    w.set(cr, 2, None);
    let first = standing(&w)[0];
    w.set(cr, 3, None);
    w.set(cr, 2, None);
    let r = w.undo_of(first).expect("undone");
    assert_eq!(facts(&r), [(cr, Fact::Field(FIELD))]);
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(2)));
}

/// #10541: a newer edit is undone after the older one whose things it was about: what it took away in a place that is
/// gone by now is not brought back, and is named, what it moved there is gone with it, and neither shuts the line.
#[test]
fn i10541_a_newer_edit_is_undone_after_the_one_it_was_about() {
    let mut w = W::new(KEPT_MOST);
    w.furnish(None);
    let [room_, crate_] = ["souls:room", "souls:crate"].map(|k| kind(&w.header, k));
    let house = vec![
        place(1, &room_, Ref::Node(w.root), spot(20, None)),
        place(2, &crate_, Ref::New(1), spot(2, None)),
    ];
    let names = w.edit(house, None).names;
    let (house, thrown) = (names[&1], names[&2]);
    let town = standing(&w)[0];
    let there = |w: &W, id: Id| w.live.tree().handle(id).is_some();
    // Moved by a newer edit it stands, and what it is part of with it, until that edit is undone.
    let (node, at) = (Ref::Node(house), spot(30, None));
    w.edit(vec![Op::Move { node, at }], None);
    let moved = standing(&w)[0];
    let r = w.undo_of(town).expect("undone");
    assert_eq!(facts(&r), [(house, Fact::There)]);
    assert!(standing(&w).contains(&town), "all of it stayed");
    w.undo_of(moved).expect("undone");
    let node = Ref::Node(thrown);
    w.edit(vec![Op::Remove { node }], None);
    let r = w.undo_of(town).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert!(!there(&w, house));
    let r = w.undo(&mut ok()).expect("the removal, undone");
    assert_eq!(facts(&r), [(thrown, Fact::There)]);
    assert_eq!(r.stays[0].why, Why::Nowhere);
    assert!(!there(&w, thrown));
    w.undo(&mut ok()).expect("and the ones before them");
}

/// #10541: land laid on goes again though land that was there before it was shaped since, whose shape stands; land that
/// was itself shaped since stays, and is named.
#[test]
fn i10541_land_laid_on_goes_though_other_land_was_shaped_since() {
    const ROWS: u64 = 90;
    let (mut w, cr) = world_of(true);
    let row = |k: u64, b: u8| tile(k, b, 4096);
    w.edit(
        first_set(cr, ROWS, Value::Array((0..64).map(|k| row(k, 1)).collect())),
        None,
    );
    let rows = |w: &mut W, rows: Vec<Value>| {
        let (node, field) = (Ref::Node(cr), ROWS);
        w.edit(vec![Op::Rows { node, field, rows }], None);
        standing(w)[0]
    };
    // Nobody shaped it: the old ground is back to the bit.
    let old = w.hashes(&[cr]);
    let only = rows(&mut w, vec![row(64, 9), row(65, 9)]);
    assert_ne!(w.hashes(&[cr]), old);
    let r = w.undo_of(only).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(w.hashes(&[cr]), old);
    let near = rows(&mut w, vec![row(64, 9), row(65, 9)]);
    let far = rows(&mut w, vec![row(66, 9)]);
    rows(&mut w, vec![row(5, 7)]);
    let made = |shaped: Option<(u64, u8)>, n: u64| {
        let of = |k: u64| match (k, shaped) {
            (5, _) => 7,
            (k, Some((at, b))) if k == at => b,
            _ => 1 + 8 * u8::from(k >= 64),
        };
        Some(Value::Array((0..n).map(|k| row(k, of(k))).collect()))
    };
    let r = w.undo_of(far).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(field(&w, cr, ROWS), made(None, 66));
    // The rows an undo cuts off are the last: one that was shaped since keeps its land.
    let hill = rows(&mut w, vec![row(64, 3)]);
    let r = w.undo_of(near).expect("undone");
    assert_eq!(facts(&r), [(cr, Fact::Field(ROWS))]);
    assert_eq!(field(&w, cr, ROWS), made(Some((64, 3)), 66));
    // All of it stayed, so it was not turned: the hill taken back, it is named once more and goes.
    assert!(standing(&w).contains(&near));
    w.undo_of(hill).expect("undone");
    let r = w.undo_of(near).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    assert_eq!(field(&w, cr, ROWS), made(None, 64));
}

/// #10541: a thing goes back to its spot of the open ground only while that ground lies there as the edit had left it. One
/// that was taken away, or moved off, stays so where a newer edit has made a hill or a pit since, and is named with the
/// ground; the hill gone, the same undo puts it back. A redo is asked the same.
#[test]
fn i10541_nothing_goes_back_into_ground_that_a_newer_edit_shaped() {
    use crate::ground::scene::{F_TILE_SIZE, F_TILES};
    const M: i64 = 1_000_000;
    let mut w = W::new(KEPT_MOST);
    let (room, ..) = w.furnish(None);
    let crate_ = kind(&w.header, "souls:crate");
    // Two tiles of 16 m, beside each other, each `h` mm high.
    let ground = |h: [i32; 2]| {
        let tile = |(tx, h): (u64, i32)| {
            let (heights, class) = (h.to_le_bytes().repeat(4), vec![0]);
            let at = [tx, 0].map(Value::Uint);
            Value::Array([at.to_vec(), [heights, class].map(Value::Bytes).to_vec()].concat())
        };
        Value::Array((0..).zip(h).map(tile).collect())
    };
    w.edit(first_set(room, F_TILE_SIZE, Value::Uint(16_000)), None);
    w.edit(first_set(room, F_TILES, ground([0, 0])), None);
    let at = |x: i64| {
        let mut spot = spot(x * M, None);
        spot.position.z = 3 * M;
        spot
    };
    let put = |w: &mut W, x| {
        let ops = vec![place(7, &crate_, Ref::Node(room), at(x))];
        w.edit(ops, None).names[&7]
    };
    let [gone, moved, far] = [4, 8, 20].map(|x| put(&mut w, x));
    let stands = |w: &W, id: Id| {
        let t = w.live.tree();
        Some(t.node(t.handle(id)?)?.place()?.position.x / M)
    };
    let one = |w: &mut W, op: Op| {
        w.edit(vec![op], None);
        standing(w)[0]
    };
    let node = Ref::Node;
    for height in [600, -600] {
        let takes = one(&mut w, Op::Remove { node: node(gone) });
        let moves = one(
            &mut w,
            Op::Move {
                node: node(moved),
                at: at(24),
            },
        );
        let clears = one(&mut w, Op::Remove { node: node(far) });
        w.edit(first_set(room, F_TILES, ground([height, 0])), None);
        let shaped = standing(&w)[0];
        for (edit, thing, fact) in [(takes, gone, Fact::There), (moves, moved, Fact::Place)] {
            let r = w.undo_of(edit).expect("asked");
            let why: Vec<_> = r.stays.iter().map(|s| (s.thing, s.fact, s.why)).collect();
            assert_eq!(why, [(thing, fact, Why::With(room))]);
            assert!(r.part.effects.is_empty() && standing(&w).contains(&edit));
        }
        assert_eq!((stands(&w, gone), stands(&w, moved)), (None, Some(24)));
        // The ground beside it is as it was.
        let r = w.undo_of(clears).expect("undone");
        assert!(r.stays.is_empty(), "{:?}", r.stays);
        assert_eq!(stands(&w, far), Some(20));
        w.undo_of(shaped).expect("undone");
        for edit in [takes, moves] {
            let r = w.undo_of(edit).expect("undone");
            assert!(r.stays.is_empty(), "{:?}", r.stays);
        }
        assert_eq!((stands(&w, gone), stands(&w, moved)), (Some(4), Some(8)));
    }
    // Placed on flat ground and undone, the hill redone before it: it is not put into that.
    let bench = put(&mut w, 6);
    let placed = standing(&w)[0];
    w.edit(first_set(room, F_TILES, ground([600, 0])), None);
    let shaped = standing(&w)[0];
    w.undo_of(shaped).expect("undone");
    w.undo_of(placed).expect("undone");
    let [shaped, placed] = [0, 1].map(|i| w.history.undone[i].first);
    w.redo_of(shaped).expect("redone");
    let r = w.redo_of(placed).expect("asked");
    let why: Vec<_> = r.stays.iter().map(|s| (s.thing, s.why)).collect();
    assert_eq!(why, [(bench, Why::With(room))]);
    assert_eq!(stands(&w, bench), None);
}

/// #10541: a thing that something else was set on since, beside it and not in it, is not taken from under that: it stays
/// where it is, and is named with what stands on it, until that is gone. What the edit had put on it goes with it.
#[test]
fn i10541_nothing_is_taken_from_under_what_was_set_on_it_since() {
    let mut w = W::new(KEPT_MOST);
    let (room, ..) = w.furnish(None);
    let [crate_, key_] = ["souls:crate", "souls:key"].map(|k| kind(&w.header, k));
    let on = |surface: Id, x: i64| Spot {
        support: Support::Surface { surface, height: 0 },
        ..spot(x, None)
    };
    let ops = vec![
        place(1, &crate_, Ref::Node(room), spot(4, None)),
        place(2, &crate_, Ref::Node(room), spot(6, None)),
    ];
    let names = w.edit(ops, None).names;
    let (table, plain) = (names[&1], names[&2]);
    let town = standing(&w)[0];
    let small = w.puts(room, "souls:key", on(table, 4));
    let there = |w: &W, id: Id| w.live.tree().handle(id).is_some();
    let why = |r: &Reversed| -> Vec<_> {
        let stays = r.stays.iter();
        stays.map(|s| (s.thing, s.fact, s.why)).collect()
    };
    let r = w.undo_of(town).expect("undone");
    assert_eq!(why(&r), [(table, Fact::There, Why::Holds(small))]);
    assert!(there(&w, table) && there(&w, small) && !there(&w, plain));
    // Moved, and then set on: it stays there. What stood on it before the move does not hold it.
    let (node, at) = (Ref::Node(table), spot(9, None));
    w.edit(vec![Op::Move { node, at }], None);
    let moves = standing(&w)[0];
    let second = w.puts(room, "souls:key", on(table, 9));
    let r = w.undo_of(moves).expect("asked");
    assert_eq!(why(&r), [(table, Fact::Place, Why::Holds(second))]);
    w.foreign(second, Change::Remove { node: second });
    let r = w.undo_of(moves).expect("undone");
    assert!(r.stays.is_empty(), "{:?}", r.stays);
    // A table and the cup that the same edit set on it go together.
    let shelf = w.edit(
        vec![place(1, &crate_, Ref::Node(room), spot(12, None))],
        None,
    );
    let shelf = shelf.names[&1];
    let first = standing(&w)[0];
    w.edit(vec![place(1, &key_, Ref::Node(room), on(shelf, 12))], None);
    let newer = standing(&w)[0];
    let r = w.undo_of(first).expect("asked");
    assert_eq!(why(&r).len(), 1, "{:?}", r.stays);
    assert!(there(&w, shelf));
    w.undo_of(newer).expect("undone");
    let r = w.undo_of(first).expect("undone");
    assert!(r.stays.is_empty() && !there(&w, shelf), "{:?}", r.stays);
}

/// #10541: a newer edit that joined something to a thing of an older one, or took such a join away, has a part in it
/// whichever of the two has the join: the thing stays, named, until that edit is undone.
#[test]
fn i10541_a_newer_edits_link_holds_both_its_ends() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, ..) = w.furnish(None);
    let crate_ = kind(&w.header, "souls:crate");
    let put = |w: &mut W, x| {
        let ops = vec![place(7, &crate_, Ref::Node(room), spot(x, None))];
        let id = w.edit(ops, None).names[&7];
        (id, standing(w)[0])
    };
    for owner in [End::First, End::Second] {
        let (post, placed) = put(&mut w, 4);
        let to = Op::Move {
            node: Ref::Node(post),
            at: spot(5, None),
        };
        w.edit(vec![to], None);
        let moved = standing(&w)[0];
        let link = Op::Link {
            name: 0,
            ty: Name::new("test:near").expect("a name"),
            ends: [Ref::Node(cr), Ref::Node(post)],
            owner,
            field: 0,
            row: Vec::new(),
            door: None,
            bare: true,
        };
        w.edit(vec![link], None);
        let joined = standing(&w)[0];
        let r = w.undo_of(placed).expect("asked");
        assert_eq!(facts(&r), [(post, Fact::There)], "{owner:?}");
        assert_eq!(w.live.tree().links_at(cr).len(), 1, "it is joined");
        let r = w.undo_of(moved).expect("asked");
        assert_eq!(facts(&r), [(post, Fact::Place)], "{owner:?}");
        w.undo_of(joined).expect("undone");
        let r = w.undo_of(moved).expect("undone");
        assert!(r.stays.is_empty(), "{:?}", r.stays);
        let r = w.undo_of(placed).expect("undone");
        assert!(r.stays.is_empty(), "{:?}", r.stays);
        assert!(w.live.tree().handle(post).is_none());
    }
}

#[test]
fn a5_the_kept_before_values_are_bounded() {
    assert_eq!(KEPT_MOST, 64 * 1024 * 1024);
    // The same batches with no bound and with room for the last two: the oldest leave first.
    let run = |limit: usize| {
        let mut w = W::new(limit);
        let (_, cr, _, _) = w.furnish(None);
        let mut kept = vec![w.history.kept()];
        for to in 2..5 {
            w.set(cr, to, None);
            kept.push(w.history.kept());
        }
        (w, kept)
    };
    let (_, kept) = run(usize::MAX);
    let each: Vec<usize> = kept.windows(2).map(|k| k[1] - k[0]).collect();
    let (mut w, _) = run(each[1] + each[2]);
    assert_eq!(w.history.depth(), (2, 0));
    assert!(w.history.kept() <= each[1] + each[2]);
    w.undo(&mut ok()).expect("undone");
    w.undo(&mut ok()).expect("undone");
    assert_eq!(w.undo(&mut ok()).expect_err("dropped").name, "undo.nothing");
    println!("kept per batch {kept:?} bytes; bound {KEPT_MOST} bytes; oldest dropped first");
}

// --- #5006 row 14: each edit, undo and redo is named ------------------------------------------------------------------

/// Each effect of a creator's edit carries the named event that says what it did (a place, a move, a set, a remove;
/// an undo, a redo), naming its changes, and so gives the creator's row in the public event index at the edit's world
/// time. The parts pass the canonical reader, and the events add no state: the log with every event stripped, applied
/// from the same start, leaves the same state hash.
#[test]
fn row14_edits_undos_and_redos_are_named_and_give_the_creators_rows() {
    use crate::edit::{EV_CHANGED, EV_MOVED, EV_PLACED, EV_REMOVED};
    use replica::history::events::{Row, rows};
    use replica::views::Redactions;
    let mut w = W::new(KEPT_MOST);
    let (_room, krate, key, placed) = w.furnish(None);
    let moved = w.edit(
        vec![Op::Move {
            node: Ref::Node(krate),
            at: spot(4, None),
        }],
        None,
    );
    let set = w.set(krate, 2, None);
    let removed = w.edit(
        vec![Op::Remove {
            node: Ref::Node(key),
        }],
        None,
    );
    let undone = w.undo(&mut ok()).expect("undone");
    let redone = w.redo().expect("redone");
    let parts = [
        (placed.part, EV_PLACED),
        (moved.part, EV_MOVED),
        (set.part, EV_CHANGED),
        (removed.part, EV_REMOVED),
        (undone.part, EV_UNDONE),
        (redone.part, EV_REDONE),
    ];
    let creator = w.creator();
    let mut bare =
        Replica::start(&fixture_bytes(FIXTURE_HEADER).expect("bytes")).expect("a replica");
    for (part, kind) in &parts {
        assert_eq!(
            &Part::read(part.stored()).expect("the canonical reader takes it"),
            &**part
        );
        assert!(!part.effects.is_empty(), "{kind}");
        for e in &part.effects {
            let events = e.events.as_deref().expect("named");
            assert_eq!(events.len(), 1, "{kind}: one kind of change in each");
            assert_eq!(events[0].name.as_str(), *kind);
            assert_eq!(
                events[0].changes,
                (0..e.changes().len() as u64).collect::<Vec<_>>(),
                "{kind}: it names every change"
            );
            assert_eq!(
                rows(e, &Redactions::default()),
                vec![Row {
                    at: e.envelope.at,
                    kind: Name::new(kind).expect("a name"),
                    node: e.envelope.node,
                    actor: creator,
                }],
                "{kind}: the creator's row"
            );
        }
        bare.apply(&part.strip_events().expect("stripped"))
            .expect("applies without its events");
    }
    // A place writes one effect a parent: the room by the root, the crate by the room, the key by the crate.
    assert_eq!(parts[0].0.effects.len(), 3);
    assert_eq!(
        state_hash(bare.tree()).expect("a hash"),
        w.state(),
        "the events add no state"
    );
}

/// An effect that holds more than one kind of change has an event for each, in the order of first use, each naming
/// its own changes; each thing placed has its own, so the index's rows count them.
#[test]
fn row14_an_effect_with_two_kinds_of_change_names_each() {
    use crate::edit::{EV_CHANGED, EV_PLACED, events_of};
    let id = |n| Id::new(Scope([1; 16]), n).expect("an id");
    let (a, b, c) = (id(1), id(2), id(3));
    let set = |node| Change::Set {
        node,
        field: FIELD,
        to: Value::Uint(1),
        by: None,
    };
    let create = |node| Change::Create {
        node,
        kind: Name::new("souls:key").expect("a name"),
        pose: replica::pose::Pose {
            frame: replica::pose::Frame {
                node: a,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let events = events_of(&[set(a), create(b), set(a), create(c)]).expect("named");
    let names: Vec<(&str, &[u64])> = events
        .iter()
        .map(|e| (e.name.as_str(), e.changes.as_slice()))
        .collect();
    assert_eq!(
        names,
        vec![
            (EV_CHANGED, &[0, 2][..]),
            (EV_PLACED, &[1][..]),
            (EV_PLACED, &[3][..])
        ]
    );
    assert_eq!(events_of(&[]), None);
}

// --- #6371: a place writes its kind's timed fields at the commit --------------------------------------------------

/// #6371 (A1, A4, A5): a creator's place committed at world day 30 gives the placed thing each timed field of its kind,
/// the default's value and rate set at the commit's tick, so it reads full at once and 3,910,000 a hundred minutes
/// later, never as if made at world time zero. The check writes none (it is planned at 0, off the clock); a field the
/// place sets itself keeps its value. An undo and a redo give back the same three numbers, and the log replayed on a
/// fresh replica gives the same state hash.
#[test]
fn a_place_at_day_30_has_its_kinds_timed_fields_set_at_the_commit() {
    use crate::edit::commit_guarded_classes;
    use crate::structure::Structure;
    use replica::timed::{Bounds, Timed};
    const DAY: Micros = 24 * 3_600_000_000;
    let mut w = W::new(KEPT_MOST);
    let h = w.header.clone();
    let (room_k, crate_k) = (kind(&h, "souls:room"), kind(&h, "souls:crate"));
    let entries = replica::rules::json::parse(
        r#"{ "souls:crate": { "state": {
              "water": { "n": 28, "type": "timed", "default": { "value": 4000000, "per_s": -15, "set_us": 0 }, "min": 0, "max": 4000000 },
              "ripening": { "n": 30, "type": "timed", "default": { "value": 0, "per_s": 1, "set_us": 0 }, "min": 0 } } } }"#,
    )
    .expect("JSON");
    let timed = crate::timed::defaults_of(&entries);
    let day30 = 30 * DAY;
    let own = Timed {
        value: 9,
        per_s: 0,
        set_us: 0,
    };
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let commit_at = |w: &mut W, ops: Vec<Op>| {
        let edit = Edit {
            claim: None,
            intent: w.intents.mint().expect("an id"),
            actor: w.creator(),
            planned: w.live.version(),
            ops,
        };
        let copy = w.live.frozen();
        let checked = check(edit, &copy, &w.world).expect("checked");
        let planned = plan(checked, &copy, None).expect("planned");
        let before = Before::of(
            w.live.tree(),
            planned.checked.reads.iter().map(|(_, id)| *id),
        );
        let c = commit_guarded_classes(
            &mut w.live,
            &mut w.minter,
            &planned,
            &[],
            day30,
            &Structure::default(),
            &BTreeMap::new(),
            &timed,
        )
        .expect("committed");
        let when = When {
            at: day30,
            actor: w.creator(),
        };
        w.history.record(&before, &w.live, &c.part, None, when);
        w.append(&c.part);
        c
    };
    let mut ops = vec![
        place(0, &room_k, Ref::Node(w.root), spot(0, None)),
        place(1, &crate_k, Ref::New(0), spot(2, None)),
        place(2, &crate_k, Ref::New(0), spot(4, None)),
        place(3, &kind(&h, "souls:key"), Ref::New(0), spot(6, None)),
    ];
    if let Op::Place { fields, .. } = &mut ops[2] {
        fields.insert(30, own.to_value());
    }
    // A thing that borrows the crate's entry (field 27, as a Mars thing names its map row) gets that entry's fields.
    if let Op::Place { fields, .. } = &mut ops[3] {
        fields.insert(
            crate::forms::amounts::F_ENTRY,
            Value::Text(Name::new("souls:crate").expect("a name")),
        );
    }
    let c = commit_at(&mut w, ops);
    parts.push(c.part.stored().to_vec());
    let (room, plain, set, borrows) = (c.names[&0], c.names[&1], c.names[&2], c.names[&3]);
    let fields = |w: &W, n: Id| {
        w.live
            .tree()
            .node(w.live.tree().handle(n).expect("placed"))
            .expect("a node")
            .fields()
            .clone()
    };
    let three = |w: &W, n: Id, f: u64| Timed::from_value(&fields(w, n)[&f]).expect("three numbers");
    assert_eq!(
        three(&w, plain, 28),
        Timed {
            value: 4_000_000,
            per_s: -15,
            set_us: day30
        }
    );
    assert_eq!(
        three(&w, plain, 30),
        Timed {
            value: 0,
            per_s: 1,
            set_us: day30
        }
    );
    let water = Bounds {
        min: Some(0),
        max: Some(4_000_000),
    };
    assert_eq!(three(&w, plain, 28).at(water, day30), Ok(4_000_000));
    assert_eq!(
        three(&w, plain, 28).at(water, day30 + 6_000_000_000),
        Ok(3_910_000),
        "-15 a second for 6,000 s"
    );
    assert_eq!(three(&w, set, 30), own, "the place's own value wins");
    assert_eq!(three(&w, set, 28).set_us, day30);
    assert_eq!(
        three(&w, borrows, 28),
        three(&w, plain, 28),
        "by its borrowed entry"
    );
    assert!(
        !fields(&w, room).contains_key(&28),
        "a kind with no timed field"
    );

    // Undone and redone: the same thing, with the same three numbers.
    let placed = w.hashes(&[room, plain, set]);
    let before = fields(&w, plain);
    let r = w.undo(&mut ok()).expect("undone");
    parts.push(r.part.stored().to_vec());
    assert_eq!(w.hashes(&[plain]), vec![None]);
    let r = w.redo().expect("redone");
    parts.push(r.part.stored().to_vec());
    assert_eq!(w.hashes(&[room, plain, set]), placed);
    assert_eq!(
        fields(&w, plain),
        before,
        "redo replays the create as written"
    );

    // The log replayed on a fresh replica: the same state.
    let mut fresh =
        Replica::start(&fixture_bytes(FIXTURE_HEADER).expect("bytes")).expect("a replica");
    for p in &parts {
        fresh.apply_bytes(p).expect("replayed");
    }
    assert_eq!(state_hash(fresh.tree()).expect("a hash"), w.state());
}

/// #8380: rows into a field of rows (a land edit's terrain tiles) are written as the rows they change, and their undo
/// and redo as the rows they put back: no part carries the whole field, and each leaves the field as a set would.
#[test]
fn a_rows_edit_and_its_undo_and_redo_carry_only_the_rows_they_change() {
    const ROWS: u64 = 90;
    // A world made now, which keeps a field of tiles in blocks.
    let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
    let header = Header::read(&bytes).and_then(|h| h.beginning(1));
    let mut w = W::under(header.expect("a header"), KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let row = |k: u64, b: u8| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(vec![b; 4096]),
        ])
    };
    let whole = |b: &[u8]| Value::Array((0..64).map(|k| row(k, b[k as usize])).collect());
    let held = |w: &W| {
        let tree = w.live.tree();
        tree.node(tree.handle(cr).expect("the crate"))
            .expect("the crate")
            .fields()
            .get(&ROWS)
            .cloned()
    };
    let rows_of = |part: &Part| -> Vec<(Id, u64, Vec<Value>)> {
        part.effects
            .iter()
            .flat_map(|e| e.changes())
            .filter_map(|c| match &c.change {
                Change::Rows {
                    node, field, rows, ..
                } => Some((*node, *field, rows.clone())),
                _ => None,
            })
            .collect()
    };
    // The rows a part carries for rows that went from `was` to `now`: whole, or as their changed cells where this
    // run writes cells rows (`replica::edit::cells::writing`, off unless a run turns it on by name).
    let carried = |was: [Value; 2], now: [Value; 2]| -> Vec<Value> {
        let arr = |v: &Value| match v {
            Value::Array(a) => a.clone(),
            _ => unreachable!(),
        };
        was.iter()
            .zip(&now)
            .map(|(a, b)| {
                replica::edit::cells::writing()
                    .then(|| replica::edit::cells::write(&arr(a), &arr(b)))
                    .flatten()
                    .unwrap_or_else(|| b.clone())
            })
            .collect()
    };
    let (old, new) = ([row(5, 1), row(40, 1)], [row(5, 2), row(40, 3)]);
    let before = vec![1u8; 64];
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: whole(&before),
        }],
        None,
    );
    let mut after = before.clone();
    after[5] = 2;
    after[40] = 3;
    // Three rows sent, one the same as the field holds: the part carries the two that differ.
    let c = w.edit(
        vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows: vec![row(5, 2), row(40, 3), row(7, 1)],
        }],
        None,
    );
    assert_eq!(
        rows_of(&c.part),
        vec![(cr, ROWS, carried(old.clone(), new.clone()))]
    );
    assert!(
        c.part.stored().len() < 16 << 10,
        "{} bytes",
        c.part.stored().len()
    );
    assert_eq!(held(&w), Some(whole(&after)));
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!(
        rows_of(&r.part),
        vec![(cr, ROWS, carried(new.clone(), old.clone()))]
    );
    assert!(
        r.part.stored().len() < 16 << 10,
        "{} bytes",
        r.part.stored().len()
    );
    assert_eq!(held(&w), Some(whole(&before)), "the rows before it");
    let r = w.redo().expect("redone");
    assert_eq!(
        rows_of(&r.part),
        vec![(cr, ROWS, carried(old.clone(), new.clone()))]
    );
    assert_eq!(held(&w), Some(whole(&after)));
    // A row the field does not hold is added after the last, and its part carries that row alone; its undo takes it off
    // again and carries none (a ground laid on: `Change::Rows`' `len`).
    let c = w.edit(
        vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows: vec![row(64, 9)],
        }],
        None,
    );
    let len_of = |part: &Part| {
        let mut all = part.effects.iter().flat_map(|e| e.changes());
        all.find_map(|c| match &c.change {
            Change::Rows { len, .. } => *len,
            _ => None,
        })
    };
    let Value::Array(mut longer) = whole(&after) else {
        unreachable!()
    };
    longer.push(row(64, 9));
    let longer = Value::Array(longer);
    assert_eq!(rows_of(&c.part), vec![(cr, ROWS, vec![row(64, 9)])]);
    assert_eq!(len_of(&c.part), Some(65));
    assert_eq!(held(&w), Some(longer.clone()));
    let r = w.undo(&mut ok()).expect("undone");
    assert_eq!(rows_of(&r.part), vec![(cr, ROWS, Vec::new())]);
    assert_eq!(len_of(&r.part), Some(64));
    assert!(r.part.stored().len() < 4 << 10, "no row in it");
    assert_eq!(held(&w), Some(whole(&after)), "as it was before the row");
    let r = w.redo().expect("redone");
    assert_eq!(rows_of(&r.part), vec![(cr, ROWS, vec![row(64, 9)])]);
    assert_eq!(held(&w), Some(longer.clone()));
    // One changed and one added together (#10541): each way the part carries those alone.
    let (five, last) = (row(5, 8), row(65, 4));
    let c = w.edit(
        vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows: vec![last.clone(), five.clone()],
        }],
        None,
    );
    let both = held(&w);
    let written = vec![(cr, ROWS, vec![five, last])];
    assert_eq!(
        (rows_of(&c.part), len_of(&c.part)),
        (written.clone(), Some(66))
    );
    let r = w.undo(&mut ok()).expect("undone");
    let back = vec![(cr, ROWS, vec![row(5, 2)])];
    assert_eq!((rows_of(&r.part), len_of(&r.part)), (back, Some(65)));
    assert_eq!(held(&w), Some(longer), "as it was before both");
    let r = w.redo().expect("redone");
    assert_eq!((rows_of(&r.part), len_of(&r.part)), (written, Some(66)));
    assert_eq!(held(&w), both);
}

/// #10197: a world made before a field of tiles was kept in blocks writes nothing a build from then does not read: a row
/// that the field did not hold is added, taken off and put back as a set of the whole field, as it always was.
#[test]
fn a_row_added_in_a_world_from_before_blocks_is_a_set_of_the_field() {
    const ROWS: u64 = 90;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    assert!(!w.live.header().tiles_in_blocks());
    let row = |k: u64| {
        let bytes = Value::Bytes(vec![1; 4096]);
        Value::Array(vec![Value::Uint(k), Value::Uint(0), bytes])
    };
    let whole = |n: u64| Value::Array((0..n).map(row).collect());
    let on = Ref::Node(cr);
    let set = Op::Set {
        node: on,
        field: ROWS,
        to: whole(64),
    };
    w.edit(vec![set], None);
    let add = Op::Rows {
        node: on,
        field: ROWS,
        rows: vec![row(64)],
    };
    let added = w.edit(vec![add], None).part;
    let undone = w.undo(&mut ok()).expect("undone").part;
    let redone = w.redo().expect("redone").part;
    for (part, n) in [(added, 65), (undone, 64), (redone, 65)] {
        let changes: Vec<&Change> = part
            .effects
            .iter()
            .flat_map(|e| e.changes())
            .map(|c| &c.change)
            .collect();
        assert!(
            matches!(changes[..], [Change::Set { node, field: ROWS, to, .. }]
                if *node == cr && *to == whole(n)),
            "{n} rows"
        );
    }
}

/// A row at (`k`, 0) of `bytes` bytes, each `b`.
fn tile(k: u64, b: u8, bytes: usize) -> Value {
    Value::Array(vec![
        Value::Uint(k),
        Value::Uint(0),
        Value::Bytes(vec![b; bytes]),
    ])
}

/// A world made now, which keeps a field of tiles in blocks, or one from before.
fn world_of(in_blocks: bool) -> (W, Id) {
    let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
    let mut header = Header::read(&bytes).expect("a header");
    if in_blocks {
        header = header.beginning(1).expect("a header");
    }
    let mut w = W::under(header, KEPT_MOST);
    assert_eq!(w.live.header().tiles_in_blocks(), in_blocks);
    let (_, cr, _, _) = w.furnish(None);
    (w, cr)
}

/// #10197: what an undo compares it reads of a field in blocks as it is now, never as a save last had it. Another writer's
/// change to a tile, to one far from the edit's or to the edit's own, refuses the undo with no save in between and with
/// one; that change taken back lets it through.
#[test]
fn an_undo_reads_a_field_in_blocks_as_it_is_now_and_not_as_it_was_saved() {
    const ROWS: u64 = 90;
    for (saved_after_edit, saved_after_other) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        for other in [5, 60] {
            let what = format!("{saved_after_edit} {saved_after_other} {other}");
            let (mut w, cr) = world_of(true);
            let save = |w: &mut W| {
                let tree = w.live.tree_for_seal();
                tree.state_hashes().expect("the state's hashes");
            };
            let to = Value::Array((0..64).map(|k| tile(k, 1, 4096)).collect());
            w.edit(first_set(cr, ROWS, to), None);
            save(&mut w);
            let one = Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![tile(5, 2, 4096)],
            };
            w.edit(vec![one], None);
            if saved_after_edit {
                save(&mut w);
            }
            let put = |w: &mut W, b: u8| {
                let rows = vec![tile(other, b, 4096)];
                let (node, field, len) = (cr, ROWS, None);
                w.foreign(
                    cr,
                    Change::Rows {
                        node,
                        field,
                        rows,
                        len,
                    },
                );
            };
            put(&mut w, 7);
            if saved_after_other {
                save(&mut w);
            }
            // The row it wrote stays when somebody wrote that one since; any other of theirs stays beside it.
            let r = w.undo(&mut ok()).expect("undone");
            let stays = (other == 5).then_some((cr, Fact::Field(ROWS)));
            assert_eq!(facts(&r), Vec::from_iter(stays), "{what}");
            let theirs = |k: u64| if k == other { 7 } else { 1 };
            let now = Value::Array((0..64).map(|k| tile(k, theirs(k), 4096)).collect());
            assert_eq!(field(&w, cr, ROWS), Some(now), "{what}");
        }
    }
}

/// #10541: rows taken out of a field, from its end or from among others, come back in their places with an undo, go again
/// with a redo, and leave the state that a field set whole has. In blocks no more is written than the rows after the first
/// one gone; and what somebody wrote since of a row before those is no reason not to take them back.
#[test]
fn rows_taken_out_come_back_in_their_places() {
    const ROWS: u64 = 90;
    let whole = |without: &[u64]| {
        let stay = (0..64).filter(|k| !without.contains(k));
        Value::Array(stay.map(|k| tile(k, 1, 4096)).collect())
    };
    let named = |k: u64| {
        let hash = replica::edit::row_hash(&tile(k, 1, 4096)).expect("a row");
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(hash.to_vec()),
        ])
    };
    for in_blocks in [true, false] {
        for gone in [vec![62, 63], vec![40, 60, 63], vec![63, 41], vec![0, 9]] {
            let what = format!("in blocks {in_blocks}, {gone:?}");
            let (mut w, cr) = world_of(in_blocks);
            // What a save names the field by; and the state's hashes from what is kept are those worked out whole.
            let hashes = |w: &mut W| {
                let tree = w.live.tree_for_seal();
                let kept = tree.state_hashes().expect("hashes");
                assert_eq!(kept, tree.state_hashes_whole().expect("hashes"), "{what}");
                tree.blocks_hash(tree.handle(cr).expect("the crate"), ROWS)
            };
            w.edit(first_set(cr, ROWS, whole(&[])), None);
            let full = hashes(&mut w);
            assert_eq!(full.is_some(), in_blocks);
            let took = w.edit(
                vec![Op::RowsOut {
                    node: Ref::Node(cr),
                    field: ROWS,
                    rows: gone.iter().map(|k| named(*k)).collect(),
                }],
                None,
            );
            assert_eq!(field(&w, cr, ROWS), Some(whole(&gone)), "{what}");
            let first = *gone.iter().min().expect("some");
            let after = (first..64).filter(|k| !gone.contains(k)).count();
            let most = match in_blocks && first > 0 {
                true => after * 4_200 + 2_000,
                false => 64 * 4_200,
            };
            let long = took.part.stored().len();
            println!("{what}: {long} bytes");
            assert!(long <= most, "{what}: {long} bytes, {most} at most");
            let without = hashes(&mut w);
            let (mut other, crate_) = world_of(in_blocks);
            other.edit(first_set(crate_, ROWS, whole(&gone)), None);
            assert_eq!(field(&other, crate_, ROWS), field(&w, cr, ROWS));
            assert_eq!(crate_, cr);
            assert!(hashes(&mut other) == without, "{what}: as if never there");
            for _ in 0..2 {
                assert!(w.undo(&mut ok()).expect("undone").stays.is_empty());
                assert_eq!(field(&w, cr, ROWS), Some(whole(&[])), "{what}");
                assert!(hashes(&mut w) == full, "{what}: as it was");
                assert!(w.redo().expect("done again").stays.is_empty());
                assert_eq!(field(&w, cr, ROWS), Some(whole(&gone)), "{what}");
                assert!(hashes(&mut w) == without, "{what}: and gone again");
            }
            // A row is written since: before those that went it is nobody's concern, after the first of them it is.
            let other = if gone.contains(&60) { 50 } else { 20 };
            let change = Change::Rows {
                node: cr,
                field: ROWS,
                rows: vec![tile(other, 7, 4096)],
                len: None,
            };
            w.foreign(cr, change);
            let r = w.undo(&mut ok()).expect("undone");
            let alone = in_blocks && first > other;
            let stays = (!alone).then_some((cr, Fact::Field(ROWS)));
            assert_eq!(facts(&r), Vec::from_iter(stays), "{what}");
            let mut want = whole(if alone { &[] } else { &gone });
            if let Value::Array(rows) = &mut want {
                let at = rows.iter().position(|r| *r == tile(other, 1, 4096));
                rows[at.expect("the row")] = tile(other, 7, 4096);
            }
            assert_eq!(field(&w, cr, ROWS), Some(want), "{what}");
        }
    }
}

/// #10197: whether a world keeps a field of tiles in blocks changes no answer of its history. The same edits, undos,
/// redos, other writers' changes and saves, drawn at random, on a world made now and on one from before blocks: each
/// step is taken by both or refused by both by the same name, and leaves the same field and says the same of it. But
/// for one (#10541): rows laid on, or taken off, are undone beside rows that others wrote since, and only in blocks, for
/// in one record the field is set whole, so there it stays; both worlds then begin again. An
/// edit writes rows the field holds, adds some, takes the last ones off, or sets the field and writes rows of it or
/// another field at once; so the field is now in blocks and now one record, on either side of 64 KiB. The last world's
/// is always one record.
#[test]
fn a_history_answers_alike_with_a_field_in_blocks_and_in_one() {
    const ROWS: u64 = 90;
    let (mut taken, mut crossed) = (0, 0);
    let (mut left, mut apart) = (0, 0);
    for (seed, bytes) in [(1_u64, 4096), (2, 4096), (3, 4096), (4, 4096), (5, 64)] {
        let mut at = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut draw = |n: u64| {
            at ^= at << 13;
            at ^= at >> 7;
            at ^= at << 17;
            at % n
        };
        // The crate itself was placed before the history began: no undo takes it away.
        let begun = || {
            [true, false].map(|in_blocks| {
                let (mut w, cr) = world_of(in_blocks);
                w.history = History::with_limit(KEPT_MOST);
                (w, cr)
            })
        };
        let (mut worlds, mut new) = (begun(), true);
        let held = |w: &W, cr: Id| {
            let tree = w.live.tree();
            let n = tree.node(tree.handle(cr).expect("the crate"));
            let v = n.expect("the crate").fields().get(&ROWS).cloned();
            let cut = v.as_ref().is_some_and(|v| tree.keeps_in_blocks(ROWS, v));
            (v, cut)
        };
        let whole = |n: u64, b: u8| Value::Array((0..n).map(|k| tile(k, b, bytes)).collect());
        for step in 0..400 {
            let what = if std::mem::take(&mut new) {
                11
            } else {
                draw(17)
            };
            let (now, cut) = held(&worlds[0].0, worlds[0].1);
            let len = match &now {
                Some(Value::Array(rows)) => rows.len() as u64,
                _ => 0,
            };
            // The field's length after a set: 16 rows and more are 64 KiB.
            let to = [3, 14, 17, 40, 64][draw(5) as usize];
            let mut some = |n: u64| -> Vec<Value> {
                let picked: BTreeSet<u64> = (0..=draw(3)).map(|_| draw(n.max(1))).collect();
                let rows = picked.iter();
                rows.map(|k| tile(*k, draw(3) as u8, bytes)).collect()
            };
            let mut rows = some(if what == 14 { to } else { len });
            if what == 12 {
                rows.extend((0..=draw(3)).map(|k| tile(len + k, 5, bytes)));
            }
            let mut said = Vec::new();
            for (w, cr) in &mut worlds {
                let (node, field) = (Ref::Node(*cr), ROWS);
                let written = |rows: &[Value]| Op::Rows {
                    node,
                    field,
                    rows: rows.to_vec(),
                };
                let set = |field: u64, to: Value| Op::Set { node, field, to };
                let ops = match what {
                    0..=3 | 12 => vec![written(&rows)],
                    11 => vec![set(ROWS, whole(64, 1))],
                    // the last rows taken off, the others as they are
                    13 => match &now {
                        Some(Value::Array(all)) if to < len => {
                            vec![set(ROWS, Value::Array(all[..to as usize].to_vec()))]
                        }
                        _ => vec![set(ROWS, whole(to, 2))],
                    },
                    14 => vec![set(ROWS, whole(to, 1)), written(&rows)],
                    15 => vec![written(&rows), set(91, Value::Uint(step))],
                    _ => Vec::new(),
                };
                let got = match what {
                    4..=6 => w.undo(&mut ok()).map(|r| r.stays),
                    7 => w.redo().map(|r| r.stays),
                    8 | 9 => {
                        let node = *cr;
                        let rows = rows.clone();
                        let change = Change::Rows {
                            node,
                            field,
                            rows,
                            len: None,
                        };
                        w.foreign(node, change);
                        Ok(Vec::new())
                    }
                    10 | 16 => {
                        let tree = w.live.tree_for_seal();
                        tree.state_hashes().expect("the state's hashes");
                        Ok(Vec::new())
                    }
                    _ => {
                        w.edit(ops, None);
                        Ok(Vec::new())
                    }
                };
                said.push((got.map_err(|e| e.name), w.history.depth(), held(w, *cr).0));
            }
            let stays_in_one = matches!(
                (&said[0].0, &said[1].0),
                (Ok(none), Ok(one)) if none.is_empty() && matches!(
                    one[..],
                    [Stays { fact: Fact::Field(ROWS), why: Why::Changed(Some(_)), .. }]
                )
            );
            if (4..=7).contains(&what) && stays_in_one {
                apart += 1;
                (worlds, new) = (begun(), true);
                continue;
            }
            assert_eq!(said[0].0, said[1].0, "seed {seed}, step {step}");
            assert!(said[0] == said[1], "seed {seed}, step {step}: the field");
            crossed += u32::from(cut != held(&worlds[0].0, worlds[0].1).1);
            match &said[0].0 {
                Err(name) => assert!(!name.contains("conflict"), "{name}"),
                Ok(stays) if !stays.is_empty() => left += 1,
                Ok(_) if (4..=7).contains(&what) => taken += 1,
                Ok(_) => {}
            }
        }
    }
    println!(
        "{taken} undos and redos taken whole, {left} left a field, {crossed} times across 64 KiB, {apart} times apart"
    );
    assert!(
        taken > 100 && left > 20 && crossed > 100,
        "every answer was met often: {taken} whole, {left} left one, {crossed} across"
    );
}

/// #8380: an edit that changes nothing is a batch of its own: its undo writes nothing and leaves the edit before it in
/// place, also when another writer has since changed the node it read; the edit before it is undone by the next undo.
#[test]
fn an_edit_that_changed_nothing_is_undone_alone_and_never_blocks_the_undos_before_it() {
    const ROWS: u64 = 90;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(None);
    let row = |b: u8| {
        Value::Array(vec![
            Value::Uint(0),
            Value::Uint(0),
            Value::Bytes(vec![b; 64]),
        ])
    };
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Array(vec![row(1)]),
        }],
        None,
    );
    w.set(key, 7, None);
    let same = vec![Op::Rows {
        node: Ref::Node(cr),
        field: ROWS,
        rows: vec![row(1)],
    }];
    let state = w.state();
    let c = w.edit(same, None);
    assert!(c.part.effects.is_empty(), "nothing is written");
    assert_eq!(w.state(), state);
    // Another writer changes the node the edit read.
    w.foreign(
        cr,
        Change::Set {
            node: cr,
            field: FIELD,
            to: Value::Uint(5),
            by: None,
        },
    );
    let state = w.state();
    let r = w.undo(&mut ok()).expect("the edit of nothing is undone");
    assert!(r.part.effects.is_empty(), "its undo writes nothing");
    assert_eq!(w.state(), state, "and leaves the edit before it in place");
    let r = w.redo().expect("and redone");
    assert!(r.part.effects.is_empty());
    assert_eq!(w.state(), state);
    w.undo(&mut ok()).expect("undone again");
    let r = w.undo(&mut ok()).expect("then the edit before it");
    assert_eq!(r.part.effects.len(), 1);
    assert_ne!(w.state(), state);
    let tree = w.live.tree();
    let held = tree
        .node(tree.handle(key).expect("the key"))
        .expect("the key");
    assert_eq!(
        held.fields().get(&FIELD),
        Some(&Value::Uint(0)),
        "the key's value before it"
    );
}

/// #8380: an edit that changed nothing is told as the creator made it (when, by whom, a `first` of its own), the pages
/// of what is told step past it to the end, and the limit trims it as it trims any other edit.
#[test]
fn an_edit_that_changed_nothing_is_told_paged_past_and_trimmed() {
    const ROWS: u64 = 90;
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(None);
    // Kept from here on: the fixture's first edit is its first effect, sequence 0, and a `first` of 0 names no edit
    // to page from.
    w.history = History::with_limit(KEPT_MOST);
    let row = Value::Array(vec![
        Value::Uint(0),
        Value::Uint(0),
        Value::Bytes(vec![1; 64]),
    ]);
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Array(vec![row.clone()]),
        }],
        None,
    );
    let same = || {
        vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows: vec![row.clone()],
        }]
    };
    // Nothing, nothing again, a change, nothing.
    for n in 0..4 {
        if n == 2 {
            w.set(key, 7, None);
        } else {
            let c = w.edit(same(), None);
            assert!(c.part.effects.is_empty(), "nothing is written");
        }
    }
    let (all, older) = w.history.told(None, 64);
    assert_eq!(older, 0);
    let Actor::Creator(me) = w.creator() else {
        panic!("a creator")
    };
    let nothing = &all[0];
    assert!(nothing.things.is_empty());
    assert_eq!(
        (nothing.at, nothing.by),
        (w.at, Some(me)),
        "when and by whom"
    );
    assert!(all.iter().all(|e| e.first != 0 && e.by == Some(me)));
    // #8380: a page reads `first` as a JavaScript number, exact only up to 2^53 - 1.
    assert!(
        all.iter().all(|e| e.first <= super::NOTHING_TOP),
        "every told first is exact in JavaScript"
    );
    let firsts: BTreeSet<u64> = all.iter().map(|e| e.first).collect();
    assert_eq!(
        firsts.len(),
        all.len(),
        "each is told by a `first` of its own"
    );
    // A page of one at a time reaches the oldest, and never comes back.
    let (mut before, mut seen) = (None, Vec::new());
    for _ in 0..all.len() + 2 {
        let (page, _) = w.history.told(before, 1);
        let Some(e) = page.first() else { break };
        assert!(seen.len() < all.len(), "the pages end");
        seen.push(e.clone());
        before = Some(e.first);
    }
    assert_eq!(seen, all, "each once, the oldest last");
    // Undone and redone, it is told with its own `first`, when it turned and by whom.
    let first = all[0].first;
    w.undo(&mut ok()).expect("undone");
    let (now, _) = w.history.told(None, 1);
    assert_eq!((now[0].first, now[0].state), (first, State::Undone));
    assert_eq!((now[0].turned, now[0].turned_by), (Some(w.at), Some(me)));
    w.redo().expect("redone");
    // Edits of nothing alone fill a history to its limit, and the oldest leave.
    let kept = w.history.kept();
    let mut w = W::new(kept + 1_000);
    let (_, cr, _, _) = w.furnish(None);
    w.edit(
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Array(vec![row.clone()]),
        }],
        None,
    );
    for _ in 0..200 {
        let rows = vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows: vec![row.clone()],
        }];
        assert!(w.edit(rows, None).part.effects.is_empty());
    }
    assert!(w.history.kept() <= kept + 1_000);
    let (told, older) = w.history.told(None, usize::MAX);
    assert!(
        told.len() < 200 && older == 0,
        "the limit trims edits of nothing: {} kept",
        told.len()
    );
}

// --- What the creator is told (#8862) ---------------------------------------------------------------------------------

#[test]
fn the_kept_edits_say_what_they_did_where_and_what_an_undo_took_back() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(Some("walls"));
    let h = w.header.clone();
    let box_kind = kind(&h, "souls:crate");
    let closes = |t: &Tree, parent: Id| {
        let n = t.handle(parent).and_then(|h| t.node(h));
        n.is_some_and(|n| *n.kind() == box_kind)
    };
    // A key out of the crate, as the world records an edit: with its own rule of what is closed.
    let edit = |w: &mut W, ops: Vec<Op>| {
        let edit = Edit {
            claim: None,
            intent: w.intents.mint().expect("an id"),
            actor: w.creator(),
            planned: w.live.version(),
            ops,
        };
        let copy = w.live.frozen();
        let planned = plan(check(edit, &copy, &w.world).expect("checked"), &copy, None);
        let planned = planned.expect("planned");
        w.at += 1_000;
        let reads = planned.checked.reads.iter().map(|(_, id)| *id);
        let before = Before::of(w.live.tree(), reads).closing(w.live.tree(), &closes);
        let c = commit(&mut w.live, &mut w.minter, &planned, &[], w.at).expect("committed");
        let when = When {
            at: w.at,
            actor: w.creator(),
        };
        w.history
            .record_told(&before, &w.live, &c.part, None, when, &closes);
        c
    };
    edit(
        &mut w,
        vec![Op::Remove {
            node: Ref::Node(key),
        }],
    );
    let again = place(0, &kind(&h, "souls:key"), Ref::Node(cr), spot(0, Some(1)));
    let new = edit(&mut w, vec![again]).names[&0];
    let name = |s: &str| Name::new(s).unwrap();
    let in_crate = Some((cr, name("souls:crate")));
    let thing = |did, node, kind: &str, parent: &Option<(Id, Name)>, closed| Thing {
        did,
        node,
        kind: name(kind),
        parent: parent.clone(),
        closed,
    };

    let (told, older) = w.history.told(None, 64);
    assert_eq!((told.len(), older), (3, 0));
    let placed = thing(Did::Placed, new, "souls:key", &in_crate, true);
    assert_eq!(told[0].things, std::slice::from_ref(&placed));
    let removed = thing(Did::Removed, key, "souls:key", &in_crate, true);
    assert_eq!(told[1].things, [removed], "a thing that is gone is named");
    // What was placed with things in it is one thing, and the build's step it was.
    let at_root = Some((w.root, name("souls:place")));
    let furnished = thing(Did::Placed, room, "souls:room", &at_root, false);
    assert_eq!(told[2].things, [furnished]);
    let step = told[2].step.clone().expect("a step");
    assert_eq!(step, ("house".to_owned(), "walls".to_owned()));
    assert!(told[0].at > told[1].at && told[1].at > told[2].at);
    assert!(told.iter().all(|e| e.state == State::Made));

    // An undo and its redo are the same edit, told as it was made, with when it turned.
    let undo = w.undo(&mut ok()).expect("undone");
    let (now, _) = w.history.told(None, 64);
    assert_eq!((now.len(), now[0].state), (3, State::Undone));
    assert_eq!(
        now[0].things,
        std::slice::from_ref(&placed),
        "what the undo took back"
    );
    assert_eq!(
        (now[0].first, now[0].turned),
        (first(&undo.part), Some(w.at))
    );
    assert_eq!(now[0].at, told[0].at);
    assert_eq!(now[1], told[1], "the next an undo takes back");
    w.redo().expect("redone");
    let (now, _) = w.history.told(None, 64);
    assert_eq!(
        (now[0].state, &now[0].things),
        (State::Redone, &vec![placed])
    );

    // Page by page, and nothing once it is no longer kept.
    let (page, older) = w.history.told(None, 2);
    assert_eq!((page.len(), older), (2, 1));
    let (rest, older) = w.history.told(Some(page[1].first), 2);
    assert_eq!((rest, older), (vec![told[2].clone()], 0));
    assert_eq!(w.history.told(Some(999_999), 2), (Vec::new(), 0));
    assert_eq!(History::default().told(None, 64), (Vec::new(), 0));

    // A thing that goes together with the closed container it is in is still told as in one, and who did it is named.
    let gone = |id| Op::Remove {
        node: Ref::Node(id),
    };
    edit(&mut w, vec![gone(new), gone(cr)]);
    let (told, _) = w.history.told(None, 1);
    let removed = thing(Did::Removed, new, "souls:key", &in_crate, true);
    assert_eq!(told[0].things[0], removed);
    let its_crate = &told[0].things[1];
    assert_eq!((its_crate.node, its_crate.closed), (cr, false));
    let Actor::Creator(me) = w.creator() else {
        panic!("a creator")
    };
    assert_eq!((told[0].by, told[0].turned_by), (Some(me), None));
    w.undo(&mut ok()).expect("undone");
    assert_eq!(w.history.told(None, 1).0[0].turned_by, Some(me));
}

#[test]
fn an_edit_of_many_things_is_told_with_the_first_of_them_and_a_count() {
    let mut w = W::new(KEPT_MOST);
    let (room, ..) = w.furnish(None);
    let h = w.header.clone();
    let many = 2 * THINGS_MOST as u64 + 1;
    let ops = (0..many)
        .map(|n| {
            let at = spot(10 * (n as i64 + 1), None);
            place(n, &kind(&h, "souls:crate"), Ref::Node(room), at)
        })
        .collect();
    w.edit(ops, None);
    let (told, _) = w.history.told(None, 1);
    assert_eq!(told[0].things.len(), THINGS_MOST);
    assert_eq!(told[0].more, many - THINGS_MOST as u64);
}

/// #8936: the edit of the world's very first effect is told with `first` 0. A reader that pages back by `first` alone
/// reaches it, then asks for those before it and is told none: never the newest page again.
#[test]
fn the_edit_of_the_first_effect_is_paged_back_to_and_past() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, c) = w.furnish(None);
    assert_eq!(first(&c.part), 0, "the world's first effect");
    w.set(cr, 2, None);
    w.set(cr, 3, None);
    let (all, _) = w.history.told(None, 64);
    assert_eq!(all.len(), 3);
    assert_eq!(all[2].first, 0, "the oldest is told with first 0");
    // Page by page, by `first` alone (the count of older ones not read): each once, then nothing.
    let (mut before, mut seen) = (None, Vec::new());
    for _ in 0..all.len() + 2 {
        let (page, _) = w.history.told(before, 1);
        let Some(e) = page.first() else { break };
        seen.push(e.clone());
        before = Some(e.first);
    }
    assert_eq!(seen, all, "each once, the oldest last, and none again");
    assert_eq!(w.history.told(Some(0), 64), (Vec::new(), 0));
}
