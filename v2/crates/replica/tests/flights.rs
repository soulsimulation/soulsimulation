//! Subtrees in flight (#8942): nested flights read back from a checkpoint, a flight's old parent stays while the flight
//! is open, and ids held in flight are not fresh. Each step goes to the tree and the harness alike (`both`).

use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, FIXTURE_HEADER, FIXTURES, Header,
    Part, Rest, State, TransferRec, fixture_bytes,
};
use replica::encode::{Name, Value, encode};
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::tree::{Rules, Tree};
use replica::world_model::{Audience, End, FIXTURE_KINDS, FIXTURE_SCOPE_SOULS, parse_kinds, show};
use std::collections::{BTreeMap, BTreeSet};

fn ee(n: u64) -> Id {
    Id::new(replica::ids::Scope([0xee; 16]), n).unwrap()
}

fn dd(n: u64) -> Id {
    Id::new(FIXTURE_SCOPE_SOULS, n).unwrap()
}

fn header() -> Header {
    Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
}

fn part(name: &str) -> Part {
    let text = FIXTURES.iter().find(|(n, _)| *n == name).unwrap().1;
    Part::read(&fixture_bytes(text).unwrap()).unwrap()
}

fn rules() -> Rules {
    Rules {
        kinds: parse_kinds(FIXTURE_KINDS).unwrap(),
        souls: [dd(100), dd(101)].into(),
        audiences: BTreeMap::new(),
        plain: Default::default(),
    }
}

fn kind(h: &Header, plain: &str) -> Name {
    h.kinds
        .iter()
        .find(|k| k.as_str().starts_with(&format!("{plain}@")))
        .unwrap()
        .clone()
}

/// T6's base world in a tree and in the harness: a room under the root, a body in it holding a cup (link 3 is the
/// body's, link 5 the cup's), a key and a crate.
fn base() -> (Header, Tree, State) {
    let h = header();
    let mut t = Tree::start(h.zone, kind(&h, "souls:place"));
    t.commit(&h, &part("0-base"), &rules()).unwrap();
    let mut s = State::start(h.zone, kind(&h, "souls:place"));
    s.apply(&h, &part("0-base")).unwrap();
    (h, t, s)
}

fn pose(parent: Id) -> Pose {
    Pose {
        frame: Frame {
            node: parent,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: parent,
            height: 0,
        },
    }
}

fn effect(sequence: u64, node: Id, changes: Vec<Change>) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
        events: None,
        rest: Rest::new(),
    }
}

fn transfer(seq: u64, writer: Id, t: TransferRec) -> Effect {
    let mut e = effect(seq, writer, vec![]);
    e.body = Body::Transfer(t);
    e
}

fn leave(h: &Header, seq: u64, id: Id, node: Id) -> Effect {
    transfer(
        seq,
        node,
        TransferRec::Leave {
            transfer: id,
            node,
            lineage: h.lineage,
            zone: ee(99),
            pose: pose(ee(99)),
        },
    )
}

fn back(seq: u64, writer: Id, id: Id) -> Effect {
    transfer(
        seq,
        writer,
        TransferRec::Return {
            transfer: id,
            reason: Name::new("souls:no-room").unwrap(),
        },
    )
}

fn settle(seq: u64, writer: Id, id: Id) -> Effect {
    transfer(seq, writer, TransferRec::Settle { transfer: id })
}

fn part_of(h: &Header, effects: Vec<Effect>) -> Part {
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(h.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    Part::read(&encode(&v).unwrap()).unwrap()
}

/// One entry to the tree and the harness: both take it, or both refuse it by the same name.
fn both(h: &Header, t: &mut Tree, s: &mut State, e: Effect) -> Result<(), &'static str> {
    let p = part_of(h, vec![e]);
    let tree = t.commit(h, &p, &rules()).map_err(|r| r.name);
    let harness = s.apply(h, &p).map_err(|r| r.name);
    assert_eq!(tree, harness, "the tree and the harness agree");
    tree
}

/// The tree read back from its whole checkpoint, as a restart reads it.
fn restart(t: &Tree) -> Result<Tree, String> {
    let whole = t.seal_whole().unwrap();
    let mut all = BTreeMap::new();
    for (hash, b) in &whole.nodes {
        all.insert(hash.to_bytes(), b.clone());
    }
    for (_, hash, b) in &whole.audiences {
        all.insert(hash.to_bytes(), b.clone());
    }
    let audiences: Vec<_> = whole
        .audiences
        .iter()
        .map(|(a, hash, _)| (*a, hash.to_bytes()))
        .collect();
    Tree::unseal(&audiences, &mut |hash| {
        all.get(hash).cloned().ok_or(replica::effects::Refusal {
            name: "checkpoint-missing",
            detail: String::new(),
        })
    })
    .map_err(|r| format!("{}: {}", r.name, r.detail))
}

fn hashes(t: &Tree) -> Vec<String> {
    t.seal_whole()
        .unwrap()
        .audiences
        .iter()
        .map(|(a, h, _)| format!("{a:?} {h}"))
        .collect()
}

/// #8942 item 1: the cup leaves the body (transfer 60), then the body leaves the room (61), so the child's flight has
/// the lower id. The checkpoint of that state reads back to the same tree, and the rest of #8924's sequence (the body
/// back, the cup back under it, the body leaving again with the cup, back, removed) runs the same on the tree read
/// back, the tree that never stopped and the harness.
#[test]
fn nested_flights_read_back_from_a_checkpoint_parents_first() {
    let (h, mut t, mut s) = base();
    let (room, body, cup) = (ee(1), ee(2), ee(4));
    let (child, parent, again) = (ee(60), ee(61), ee(62));
    let n = t.to_state().next;
    both(&h, &mut t, &mut s, leave(&h, n, child, cup)).unwrap();
    both(&h, &mut t, &mut s, leave(&h, n + 1, parent, body)).unwrap();
    let mut r = restart(&t).unwrap_or_else(|e| panic!("the checkpoint reads back: {e}"));
    println!(
        "#8942: two nested flights, the child's id lower, read back: {} in flight",
        r.to_state().in_flight.len()
    );
    assert_eq!(r.to_state(), t.to_state(), "read back as it was");
    assert_eq!(r.to_state(), s, "and as the harness holds it");
    assert_eq!(hashes(&r), hashes(&t), "the same state hashes");
    let steps = |seq: u64| {
        vec![
            back(seq, room, parent),
            back(seq + 1, body, child),
            leave(&h, seq + 2, again, body),
            back(seq + 3, room, again),
            effect(seq + 4, body, vec![Change::Remove { node: body }]),
        ]
    };
    for (i, e) in steps(n + 2).into_iter().enumerate() {
        let p = part_of(&h, vec![e.clone()]);
        r.commit(&h, &p, &rules())
            .unwrap_or_else(|x| panic!("step {i} on the tree read back: {x:?}"));
        both(&h, &mut t, &mut s, e).unwrap();
        if i == 2 {
            assert_eq!(
                r.to_state().in_flight[&again]
                    .nodes
                    .keys()
                    .copied()
                    .collect::<BTreeSet<_>>(),
                BTreeSet::from([body, cup]),
                "the body's leave carries the cup, which came back under it"
            );
        }
        assert_eq!(r.to_state(), t.to_state(), "step {i}: the tree read back");
        assert_eq!(r.to_state(), s, "step {i}: the harness");
        assert_eq!(hashes(&r), hashes(&t), "step {i}: the state hashes");
    }
    assert!(!s.nodes.contains_key(&body) && !s.nodes.contains_key(&cup));
}

/// #8942 item 1: a flight's settle or return is the entry of the node it left, so that node stays while the flight is
/// open: its remove, a remove of its ancestor and the settle of a flight that carries it are refused as
/// `flight-open`, by the tree and the harness alike. Once the flight is back the remove takes both.
#[test]
fn a_flights_old_parent_stays_while_the_flight_is_open() {
    let (h, mut t, mut s) = base();
    let (root, room, body, cup) = (ee(0), ee(1), ee(2), ee(4));
    let (child, parent) = (ee(60), ee(61));
    let n = t.to_state().next;
    both(&h, &mut t, &mut s, leave(&h, n, child, cup)).unwrap();
    let remove = |seq, node| effect(seq, node, vec![Change::Remove { node }]);
    let refused = both(&h, &mut t, &mut s, remove(n + 1, body));
    println!("#8942: the old parent's remove while its child flies: {refused:?}");
    assert_eq!(refused, Err("flight-open"));
    let refused = both(&h, &mut t, &mut s, remove(n + 1, room));
    println!("#8942: its ancestor's remove: {refused:?}");
    assert_eq!(refused, Err("flight-open"));
    both(&h, &mut t, &mut s, leave(&h, n + 1, parent, body)).unwrap();
    let refused = both(&h, &mut t, &mut s, settle(n + 2, room, parent));
    println!("#8942: the settle of the flight carrying the old parent: {refused:?}");
    assert_eq!(refused, Err("flight-open"));
    assert_eq!(s.in_flight.len(), 2, "both still in flight");
    // A node that is no flight's old parent goes as ever.
    both(&h, &mut t, &mut s, remove(n + 2, ee(6))).unwrap();
    both(&h, &mut t, &mut s, back(n + 3, room, parent)).unwrap();
    both(&h, &mut t, &mut s, back(n + 4, body, child)).unwrap();
    both(&h, &mut t, &mut s, remove(n + 5, body)).unwrap();
    assert!(!s.nodes.contains_key(&body) && !s.nodes.contains_key(&cup));
    assert_eq!(t.to_state(), s, "the tree's state is the harness's");
    assert!(s.nodes.contains_key(&root) && s.nodes.contains_key(&room));
}

/// #8942 item 2: the body leaves with the cup (node 4) and the links they own (3, the body's; 5, the cup's). A create
/// reusing the cup's id and a link reusing link 3's are refused as `id-duplicate` by the tree and the harness alike,
/// so the return finds both ids its own; a fresh id is taken.
#[test]
fn ids_held_in_flight_are_not_fresh() {
    let (h, mut t, mut s) = base();
    let (room, body, cup) = (ee(1), ee(2), ee(4));
    let away = ee(61);
    let n = t.to_state().next;
    both(&h, &mut t, &mut s, leave(&h, n, away, body)).unwrap();
    assert_eq!(
        s.in_flight[&away].links.keys().copied().collect::<Vec<_>>(),
        [ee(3), ee(5)],
        "the body's leave carries the links it and the cup own"
    );
    let create = |seq, node| {
        effect(
            seq,
            room,
            vec![Change::Create {
                node,
                kind: kind(&h, "souls:key"),
                pose: pose(room),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
        )
    };
    let refused = both(&h, &mut t, &mut s, create(n + 1, cup));
    println!("#8942: a create reusing a flying node's id: {refused:?}");
    assert_eq!(refused, Err("id-duplicate"));
    let link = effect(
        n + 1,
        room,
        vec![Change::Link {
            link: ee(3),
            ty: Name::new("souls:body-of").unwrap(),
            ends: [room, dd(101)],
            owner: End::First,
            audience: Audience::Everyone,
        }],
    );
    let refused = both(&h, &mut t, &mut s, link);
    println!("#8942: a link reusing a flying link's id: {refused:?}");
    assert_eq!(refused, Err("id-duplicate"));
    both(&h, &mut t, &mut s, create(n + 1, ee(70))).unwrap();
    both(&h, &mut t, &mut s, back(n + 2, room, away)).unwrap();
    assert_eq!(
        s.nodes[&cup].parent,
        Some(body),
        "the cup is back, the body's"
    );
    assert_eq!(s.links.get(&ee(3)).map(|l| l.ends), Some([body, dd(100)]));
    assert_eq!(t.to_state(), s, "the tree's state is the harness's");
    for (id, node) in &s.nodes {
        if let Some(p) = node.parent {
            assert!(
                s.nodes.contains_key(&p),
                "{} hangs under nothing",
                show(*id)
            );
        }
    }
}

/// #8907: a leave to the leaving node itself, or to a node under it, inside this zone. The tree and the harness both
/// take it, as any leave: where a flight goes is judged when it lands. It can never land, since where it goes flies
/// with it: its arrive is refused (`node-missing`), and its return puts it back where it was. The history's walk records such a leave
/// as a move to the parent it had (`history::events`).
#[test]
fn a_leave_to_itself_or_under_itself_is_taken_and_only_comes_back() {
    let (h, mut t, mut s) = base();
    let (room, body, cup) = (ee(1), ee(2), ee(4));
    let mut n = t.to_state().next;
    for (what, node, to, from) in [
        ("to itself", body, body, room),
        ("under itself", room, cup, ee(0)),
    ] {
        let id = ee(80 + n);
        let away = TransferRec::Leave {
            transfer: id,
            node,
            lineage: h.lineage,
            zone: h.zone,
            pose: pose(to),
        };
        let taken = both(&h, &mut t, &mut s, transfer(n, node, away));
        let carried = Vec::new();
        let arrive = transfer(
            n + 1,
            to,
            TransferRec::Arrive {
                transfer: id,
                carried,
            },
        );
        let landed = both(&h, &mut t, &mut s, arrive);
        let returned = both(&h, &mut t, &mut s, back(n + 1, from, id));
        println!(
            "#8907: a leave {what}: {taken:?}; its arrive {landed:?}; its return {returned:?}"
        );
        assert_eq!(taken, Ok(()), "a leave {what} is taken");
        assert_eq!(
            landed,
            Err("node-missing"),
            "it never lands: where it goes is away"
        );
        assert_eq!(returned, Ok(()), "it comes back");
        assert_eq!(s.nodes[&node].parent, Some(from), "where it was");
        assert_eq!(t.to_state(), s, "the tree's state is the harness's");
        n = t.to_state().next;
    }
}
