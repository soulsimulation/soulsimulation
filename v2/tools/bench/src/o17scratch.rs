// A bench times on the wall clock (K7 allows tools to).
#![allow(clippy::disallowed_methods)]

use std::sync::Arc;
use std::time::Instant;

use archive::changes::{archived, arrive, base, grips, part, pose, soul};
use archive::{Archiver, Shared, script};
use directoryd::directory::store::Memory;
use replica::effects::{
    Actor, Body, Change, ChangeRec, Event, Header, LinkState, Part, State, TransferRec,
};
use replica::encode::Name;
use replica::history::events::{ClosedKinds, Indexer};
use replica::ids::{Id, Scope};
use replica::tree::Tree;
use replica::views::Redactions;
use replica::world_model::{Audience, End};

type Entry = (Id, Body, Option<Event>);

fn own(n: u64) -> Id {
    Id::new(Scope([0x79; 16]), n).expect("an id")
}

fn list(list: Vec<Change>) -> Body {
    let rec = |change| ChangeRec {
        change,
        rest: Default::default(),
    };
    Body::Changes(list.into_iter().map(rec).collect())
}

fn create(node: Id, parent: Id, kind: &Name) -> Change {
    Change::Create {
        node,
        kind: kind.clone(),
        pose: pose(parent, None),
        audience: Audience::Everyone,
        fields: Default::default(),
    }
}

fn link(id: Id, ty: &str, ends: [Id; 2]) -> Change {
    Change::Link {
        link: id,
        ty: Name::new(ty).expect("a name"),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
    }
}

/// Two Souls' bodies, their crew and the thing they move.
const BODIES: [u64; 2] = [1, 2];
const CREW: u64 = 3;
const THING: u64 = 4;

fn cast(root: Id, kind: &Name) -> Vec<Entry> {
    let (a, b, crew) = (own(BODIES[0]), own(BODIES[1]), own(CREW));
    let made = [a, b, crew, own(THING)].map(|n| create(n, root, kind));
    vec![
        (root, list(made.to_vec()), None),
        (
            a,
            list(vec![link(own(5), "souls:body-of", [a, soul(1)])]),
            None,
        ),
        (
            b,
            list(vec![link(own(6), "souls:body-of", [b, soul(2)])]),
            None,
        ),
        (a, list(vec![link(own(7), "souls:member", [a, crew])]), None),
        (b, list(vec![link(own(8), "souls:member", [b, crew])]), None),
    ]
}

/// The thing to `to`, the `n`th time, by the crew when it is `crewed`.
fn carry(header: &Header, n: u64, to: (Id, Option<u64>), crewed: bool) -> Vec<Entry> {
    let transfer = own(1_000_000 + n);
    let leave = TransferRec::Leave {
        transfer,
        node: own(THING),
        lineage: header.lineage,
        zone: header.zone,
        pose: pose(to.0, to.1),
    };
    let mut out = vec![
        (own(THING), Body::Transfer(leave), None),
        (to.0, arrive(transfer), None),
    ];
    out.extend(crewed.then(|| grips(own(CREW), own(THING), &BODIES.map(own))));
    out
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// `[index, apply]`, µs, of one part on `state`.
fn step(
    header: &Header,
    ix: &mut Indexer,
    state: &mut State,
    by: Actor,
    what: Vec<Entry>,
) -> [f64; 2] {
    let p = Part::read(&part(header, state.next, 1_000_000, by, what)).expect("a part");
    let t0 = Instant::now();
    let unseen = ix.unseen(&p.effects, state);
    let t1 = Instant::now();
    for e in &p.effects {
        state.apply_entry(header, e).expect("applies");
    }
    let t2 = Instant::now();
    ix.feed(&p.effects, &unseen, state).expect("indexed");
    let us = |d: std::time::Duration| d.as_secs_f64() * 1e6;
    [us(t1 - t0) + us(t2.elapsed()), us(t2 - t1)]
}


/// The whole archiver, from a saved state: µs of one carry, the median of 200.
fn whole(name: &str, header: &Header, tree: Tree, kind: &Name) {
    let mut tree = tree;
    let (nodes, links) = {
        let s = tree.to_state();
        (s.nodes.len(), s.links.len())
    };
    let base = base(header, &mut tree).expect("a base");
    let store = Shared(Arc::new(Memory::default()));
    let mut a = Archiver::open_based(store, "worlds/whole/", &base).expect("opens");
    let (mut next, mut record, mut took) = (tree.next(), 0, Vec::new());
    let mut push = |by, what: Vec<Entry>| {
        let count = what.len() as u64;
        let bytes = part(header, next, 1_000_000, by, what);
        let t = Instant::now();
        a.push(record, bytes).expect("archives");
        (next, record) = (next + count, record + 1);
        t.elapsed().as_secs_f64() * 1e6
    };
    push(Actor::World, cast(header.zone, kind));
    for n in 0..60 {
        let to = [(own(BODIES[0]), Some(1)), (header.zone, None)][n as usize % 2];
        took.push(push(Actor::Soul(soul(1)), carry(header, n, to, false)));
    }
    println!(
        "whole archiver, {name}, {nodes} nodes, {links} links: one carry {:.1} µs",
        median(took)
    );
}

fn main() {
    use replica::stream::public::{Projection, project, touched};
    let w = script::world(200, 90, None);
    let kind = w.kinds["souls:cup"].clone();
    let header = w.header.clone();
    let mut tree = w.tree;
    let mut state = tree.to_state();
    println!("{} nodes {} links", state.nodes.len(), state.links.len());
    let red = Redactions::default();
    let p0 = Part::read(&part(&header, state.next, 1_000_000, Actor::World, cast(header.zone, &kind))).unwrap();
    tree.apply(&header, &p0).unwrap();
    for e in &p0.effects {
        state.apply_entry(&header, e).unwrap();
    }
    let t = Instant::now();
    let v = project(&header, &state).unwrap();
    println!("project {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    let mut p = Projection::new(&header, &state, v).unwrap();
    let mut ds = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        std::hint::black_box(p.digest());
        ds.push(t.elapsed().as_secs_f64() * 1e3);
    }
    println!("digest {:.2} ms", median(ds));
    let (mut tt, mut ta, mut tc, mut tr, mut to) = (vec![], vec![], vec![], vec![], vec![]);
    for n in 0..40 {
        let to_ = [(own(BODIES[0]), Some(1)), (header.zone, None)][n as usize % 2];
        let bytes = part(&header, state.next, 1_000_000, Actor::Soul(soul(1)), carry(&header, n, to_, false));
        let pr = Part::read(&bytes).unwrap();
        let t = Instant::now();
        tree.apply(&header, &pr).unwrap();
        tt.push(t.elapsed().as_secs_f64() * 1e3);
        for e in &pr.effects {
            let t = Instant::now();
            let c = state.clone();
            tc.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            state.apply_entry(&header, e).unwrap();
            ta.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            let rows = touched(e, &c).and_then(|x| p.rows(&header, &state, &red, &x));
            tr.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            p.commit(rows.expect("told alone"));
            std::hint::black_box(p.observe().unwrap());
            std::hint::black_box(p.digest());
            to.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    // The index, on this world: µs [index, apply] of a carry part.
    let mut ix = Indexer::new(Redactions::default(), ClosedKinds::default());
    let mut s2 = state.clone();
    let mut idx = vec![];
    for n in 100..140 {
        let to_ = [(own(BODIES[0]), Some(1)), (header.zone, None)][n as usize % 2];
        idx.push(step(&header, &mut ix, &mut s2, Actor::Soul(soul(1)), carry(&header, n, to_, false)));
    }
    println!("index of a carry part µs {:.1}, its apply µs {:.1}", median(idx.iter().map(|x| x[0]).collect()), median(idx.iter().map(|x| x[1]).collect()));
    let (mut lv, mut ar) = (vec![], vec![]);
    for (i, x) in ta.iter().enumerate() {
        if i % 2 == 0 { lv.push(*x) } else { ar.push(*x) }
    }
    println!("state apply: leave {:.2} ms, arrive {:.2} ms; rows: {:?}", median(lv), median(ar), &tr[..4]);
    println!(
        "per effect ms: tree apply (part) {:.2}, state clone {:.2}, state apply {:.2}, touched+rows {:.3}, commit+observe+digest {:.2}",
        median(tt), median(tc), median(ta), median(tr), median(to)
    );
    let w = script::world(200, 90, None);
    let kind = w.kinds["souls:cup"].clone();
    whole("made up", &w.header, w.tree, &kind);
}
