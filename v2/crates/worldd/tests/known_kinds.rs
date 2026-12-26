//! The kinds a release knows and no library offers (#11113): a world has none of them until its own creator asks for one
//! by its pin, in the same edit as the things of it if they like, and any other name is refused with nothing written.

use std::collections::{BTreeMap, BTreeSet};

use import_eden::known::{Known, known};
use replica::apply::Replica;
use replica::edit::{Edit, Op, Ref, Refused, Spot, World, check};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter, Scope};
use replica::kinds::defined;
use replica::pose::{Quat, Support, Vec3};
use replica::world_model::{Audience, KIND_KNOWN, THINGS_HOLD, known_kinds, plain};

fn id(scope: u8, n: u64) -> Id {
    Id::new(Scope([scope; 16]), n).expect("an id")
}

/// The facts of a world with nothing in it: one tile of level ground, 2 m a side.
const LAND: &str = r#"{"format":"souls/import-eden/1","kinds":[],"things":[],"doors":[],"places":[],
"ground":{"tileM":2,"tiles":[{"tx":0,"tz":0,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="}]},
"bake":{},"byRef":{}}"#;

/// A world with nothing in it ([`LAND`]), which knows the release's list.
struct Empty {
    live: Replica,
    world: World,
    root: Id,
    ground: Id,
    minter: Minter,
}

impl Empty {
    fn new() -> Empty {
        let im = import_eden::load_with(LAND, &[]).expect("it loads");
        let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
        let next = im.tree.to_state().next;
        let mut kinds = im.rules.kinds;
        kinds.extend(known_kinds(&text()).expect("the lines read"));
        Empty {
            root: im.nodes["world"],
            ground: im.nodes["ground"],
            live: Replica::restored(header, im.tree, next),
            world: World {
                creator: id(0xc0, 1),
                kinds,
            },
            minter: Minter::new(Scope([0x5a; 16])),
        }
    }

    fn place(
        name: u64,
        kind: &str,
        parent: Ref,
        slot: Option<u64>,
        fields: BTreeMap<u64, Value>,
    ) -> Op {
        Op::Place {
            name,
            kind: Name::new(kind).expect("a name"),
            parent,
            at: Spot {
                slot,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: slot.map_or(Support::None, |_| Support::Slot),
            },
            audience: Audience::Everyone,
            fields,
        }
    }

    /// A creator's ask for the kind of `pin`: the pin where a definition has its record.
    fn ask(&self, name: u64, pin: &str) -> Op {
        let pin = Value::Bytes(pin.as_bytes().to_vec());
        let of = &defined::kind().0;
        Empty::place(
            name,
            of,
            Ref::Node(self.root),
            None,
            [(defined::ENTRY, pin)].into(),
        )
    }

    fn thing(&self, name: u64, kind: &str) -> Op {
        Empty::place(name, kind, Ref::Node(self.ground), None, BTreeMap::new())
    }

    fn edit_by(&mut self, actor: Id, ops: Vec<Op>) -> Result<BTreeMap<u64, Id>, Refused> {
        self.edit_under(None, actor, ops)
    }

    fn edit_under(
        &mut self,
        claim: Option<&str>,
        actor: Id,
        ops: Vec<Op>,
    ) -> Result<BTreeMap<u64, Id>, Refused> {
        let edit = Edit {
            claim: claim.map(|c| Name::new(c).expect("a name")),
            intent: id(0xde, 1),
            actor: Actor::Creator(actor),
            planned: self.live.version(),
            ops,
        };
        let checked = check(edit, &self.live, &self.world)?;
        let plan = sim::edit::plan(checked, &self.live, Some(self.ground))?;
        sim::edit::commit(&mut self.live, &mut self.minter, &plan, &[], 0).map(|c| c.names)
    }

    fn edit(&mut self, ops: Vec<Op>) -> Result<BTreeMap<u64, Id>, Refused> {
        self.edit_by(self.world.creator, ops)
    }

    fn defined(&self) -> Vec<(String, Vec<u8>)> {
        let all = defined::nodes(self.live.tree());
        all.into_iter().map(|(_, k, b)| (k, b)).collect()
    }
}

/// The list as a world's kinds text says it.
fn text() -> String {
    let floor = format!("{THINGS_HOLD}{}\n", import_eden::FLOOR);
    let lines = known().expect("the list reads");
    lines.iter().map(Known::line).chain([floor]).collect()
}

/// A known kind with a slot, and one without.
fn two() -> [String; 2] {
    let all = known().expect("the list reads");
    [true, false].map(|slots| {
        let of = all.iter().find(|k| (k.slots > 0) == slots);
        of.expect("one of each").pin.clone()
    })
}

#[test]
fn every_kind_of_the_list_is_read_from_a_worlds_text_as_the_world_has_it() {
    let list = known().expect("the list reads");
    let read = known_kinds(&text()).expect("the lines read");
    assert_eq!(list.len(), read.len(), "each has a name of its own");
    let names: BTreeSet<&str> = list.iter().map(|k| plain(&k.pin)).collect();
    assert_eq!(names.len(), list.len());
    for k in &list {
        let kind = &read[&k.pin];
        assert_eq!(kind.owner, "thing");
        assert_eq!(kind.slots.len() as u64, k.slots, "{}", k.pin);
        assert!(kind.children.contains(import_eden::FLOOR));
    }
    let pin = &list[0].pin;
    for wrong in [
        format!("{KIND_KNOWN}page {pin} 0"),
        format!("{KIND_KNOWN}page {} 0 1", plain(pin)),
        format!("{KIND_KNOWN}both {pin} 0 1"),
        format!("{KIND_KNOWN}page {pin} 65 1"),
        KIND_KNOWN.to_owned(),
    ] {
        assert!(known_kinds(&wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_creator_asks_for_a_known_kind_and_places_things_of_it_in_one_edit() {
    let mut w = Empty::new();
    let [table, pot] = two();
    let before = w.live.version();
    let r = w
        .edit(vec![w.thing(1, &table)])
        .expect_err("not of this world yet");
    assert_eq!(r.name, "edit.kind-unknown");
    assert_eq!(w.live.version(), before);

    let ops = vec![
        w.ask(1, &table),
        w.ask(2, &pot),
        w.thing(3, &table),
        Empty::place(4, &pot, Ref::New(3), Some(1), BTreeMap::new()),
    ];
    let names = w
        .edit(ops)
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let mut has = w.defined();
    has.sort();
    let mut want = vec![(table.clone(), vec![]), (pot.clone(), vec![])];
    want.sort();
    assert_eq!(has, want, "by the name alone, as a release's own");
    w.edit(vec![w.thing(1, &pot)])
        .expect("a later one needs no asking");

    let r = w.edit(vec![w.ask(1, &table)]).expect_err("it is here");
    assert_eq!(r.name, "kind.collision");
    assert!(
        r.detail.contains(&table),
        "says by which name: {}",
        r.detail
    );
    let r = w.edit(vec![Op::Remove {
        node: Ref::Node(names[&1]),
    }]);
    assert_eq!(r.expect_err("a thing is of it").name, "kind.in-use");
}

#[test]
fn what_the_release_does_not_know_and_who_is_not_the_creator_are_refused() {
    let mut w = Empty::new();
    let [table, _] = two();
    let (base, hash) = table.split_once('@').expect("a pin");
    let turned: String = hash.chars().rev().collect();
    let other = format!("{base}@1220{}", &turned[..64]);
    let made_up = format!("eden:no_such_thing@{hash}");
    let before = w.live.version();
    for (pin, code) in [
        (other.as_str(), "edit.kind-unknown"),
        (made_up.as_str(), "edit.kind-unknown"),
        (base, "kind.invalid"),
    ] {
        assert_eq!(w.edit(vec![w.ask(1, pin)]).expect_err(pin).name, code);
    }
    // one far too long is no name, and is not said again
    let long = format!("eden:{}@{hash}", "a".repeat(9_000));
    let r = w.edit(vec![w.ask(1, &long)]).expect_err("too long");
    assert_eq!(r.name, "kind.invalid");
    assert!(r.detail.len() < 400, "{} bytes", r.detail.len());
    // what is no thing (the ground's own kind) and what the world has, by whatever hash
    let ground = w
        .live
        .header()
        .kinds
        .iter()
        .find(|k| plain(k.as_str()) == import_eden::GROUND);
    let ground = ground.expect("its ground's kind").as_str().to_owned();
    let again = format!("{}@{hash}", import_eden::GROUND);
    for pin in [ground, again] {
        assert_eq!(
            w.edit(vec![w.ask(1, &pin)]).expect_err(&pin).name,
            "kind.collision"
        );
    }
    let in_ground = match w.ask(1, &table) {
        Op::Place {
            name, kind, fields, ..
        } => Empty::place(name, kind.as_str(), Ref::Node(w.ground), None, fields),
        _ => unreachable!("a place"),
    };
    assert_eq!(
        w.edit(vec![in_ground]).expect_err("at the root only").name,
        "kind.invalid"
    );
    let r = w.edit_by(id(0xc0, 2), vec![w.ask(1, &table)]);
    assert_eq!(r.expect_err("another's world").name, "edit.not-the-creator");
    assert_eq!(
        (w.live.version(), w.defined().len()),
        (before, 0),
        "nothing written"
    );
}

#[test]
fn a_kind_asked_for_goes_with_its_things_and_comes_back_as_the_world_kept_it() {
    let mut w = Empty::new();
    let [table, _] = two();
    let ops = vec![w.ask(1, &table), w.thing(2, &table)];
    let names = w
        .edit(ops)
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let gone = [2, 1].map(|n| Op::Remove {
        node: Ref::Node(names[&n]),
    });
    w.edit(gone.to_vec())
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    assert_eq!(w.defined(), vec![]);
    // what an undo of that places: the node's own fields, the name beside an empty record
    let name = Value::Text(Name::new(&table).expect("a name"));
    let kept = [
        (defined::NAME, name),
        (defined::ENTRY, Value::Bytes(vec![])),
    ];
    let back = Empty::place(1, &defined::kind().0, Ref::Node(w.root), None, kept.into());
    w.edit(vec![back, w.thing(2, &table)])
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    assert_eq!(w.defined(), vec![(table, vec![])]);
}

#[test]
fn a_helper_and_an_operator_have_no_kind_defined_by_its_name() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = Empty::new();
    let [table, _] = two();
    let own = w.world.creator;
    let helper = id(0xc0, replica::operator::HELPERS + 7);
    let name = |t: &str| Value::Text(Name::new(t).expect("a name"));
    // all about the middle, where the ask says its definition is
    let mut row = vec![name("c:house"), name("part:house")];
    row.extend([Value::Nint(9_999), Value::Nint(9_999)]);
    row.extend([Value::Uint(10_000), Value::Uint(10_000)]);
    row.push(helper.to_value());
    w.edit(vec![Op::Set {
        node: Ref::Node(w.root),
        field: F_CLAIMS,
        to: Value::Array(vec![Value::Array(row)]),
    }])
    .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let before = w.live.version();
    let sign = r#"{"format":"souls-entry/1","kind":"gene:sign","owner":"thing",
  "forms":{"ring":{"who":"anyone","steps":[{"step":"wait","us":1000000}]}}}"#;
    let record = Value::Bytes(sign.as_bytes().to_vec());
    let theirs = Empty::place(
        1,
        &defined::kind().0,
        Ref::Node(w.root),
        None,
        [(defined::ENTRY, record)].into(),
    );
    let kept = [
        (defined::NAME, name(&table)),
        (defined::ENTRY, Value::Bytes(vec![])),
    ];
    let kept = Empty::place(1, &defined::kind().0, Ref::Node(w.root), None, kept.into());
    for ask in [w.ask(1, &table), kept] {
        for (claim, by) in [(Some("c:house"), helper), (Some("c:house"), own)] {
            let r = w.edit_under(claim, by, vec![ask.clone()]);
            assert_eq!(r.expect_err("under a claim").name, "kind.not-the-creators");
        }
        let operator = replica::operator::of_principal(id(0xaa, 3)).expect("an operator");
        w.world.creator = operator;
        let r = w.edit_by(operator, vec![ask]);
        assert_eq!(r.expect_err("an operator").name, "kind.not-the-creators");
        w.world.creator = own;
    }
    assert_eq!(w.live.version(), before, "nothing written");
    // The helper is let in at all: what they are refused is the asking.
    w.edit_under(Some("c:house"), helper, vec![theirs])
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
}

#[test]
fn a_form_makes_a_known_kind_only_once_the_world_has_it() {
    let mut w = Empty::new();
    let [_, pot] = two();
    let entry = format!(
        r#"{{"format":"souls-entry/1","kind":"gene:potter","owner":"thing","forms":{{"make":{{"who":"anyone",
  "effects":[{{"change":"create","kind":"{pot}","into":"here"}}]}}}}}}"#
    );
    let record = Value::Bytes(entry.into_bytes());
    let potter = Empty::place(
        1,
        &defined::kind().0,
        Ref::Node(w.root),
        None,
        [(defined::ENTRY, record)].into(),
    );
    let r = w.edit(vec![potter.clone()]).expect_err("not here yet");
    assert_eq!(r.name, "kind.effects", "{}", r.detail);
    let names = w
        .edit(vec![potter, w.ask(2, &pot)])
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let r = w.edit(vec![Op::Remove {
        node: Ref::Node(names[&2]),
    }]);
    assert_eq!(r.expect_err("a form makes it").name, "kind.in-use");
}
