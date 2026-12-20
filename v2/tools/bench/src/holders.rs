//! `cargo run -p bench --release --bin holders -- [facts.json]`: #8851's measure, of a scripted world and, given its
//! facts (`v2/tools/import-eden/export`), of Eden.
//!
//! 1. The sum of everything the archiver writes of random histories in which links come and go: two builds that print
//!    the same sums write the same bytes.
//! 2. The public event index's time for one change of holder, by the number of links in the world, and beside it the
//!    time the state takes to apply the same part.
//! 3. The whole archiver's time for one carry.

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

fn table(name: &str, header: &Header, tree: &Tree, kind: &Name) {
    println!("\n{name}: µs of one change in the index (and in applying it to the state), medians");
    println!("| links | take | set-down | crew of two | an edit that makes 5,000 things |");
    println!("|---|---|---|---|---|");
    let root = header.zone;
    for links in [0, 10_000, 100_000] {
        let mut state = tree.to_state();
        for n in (state.links.len() + 4) as u64..links {
            let ty = ["souls:body-of", "souls:member", "souls:owns"][n as usize % 3];
            let link = LinkState {
                ty: Name::new(ty).expect("a name"),
                ends: [own(2_000_000 + n), own(3_000_000 + n)],
                owner: End::First,
                audience: Audience::Everyone,
            };
            state.links.insert(own(4_000_000 + n), link);
        }
        let closed = ClosedKinds::default();
        let mut ix = Indexer::new(Redactions::default(), closed);
        let soul = Actor::Soul(soul(1));
        step(header, &mut ix, &mut state, Actor::World, cast(root, kind));
        let (hand, ground, crew) = (
            (own(BODIES[0]), Some(1)),
            (root, None),
            (own(CREW), Some(1)),
        );
        let mut cases = [vec![], vec![], vec![]];
        for n in 0..200 {
            for (i, (to, crewed)) in [(hand, false), (ground, false), (crew, true)]
                .into_iter()
                .enumerate()
            {
                let what = carry(header, n * 4 + i as u64, to, crewed);
                cases[i].push(step(header, &mut ix, &mut state, soul, what));
            }
            let back = carry(header, n * 4 + 3, ground, true);
            step(header, &mut ix, &mut state, soul, back);
        }
        let god = Actor::Creator(Id::new(Scope([0xc0; 16]), 0).expect("an id"));
        let mut edits = Vec::new();
        for _ in 0..3 {
            let mut s = state.clone();
            let made = (0..5_000).map(|n| create(own(5_000_000 + n), root, kind));
            let what = vec![(root, list(made.collect()), None)];
            edits.push(step(header, &mut ix, &mut s, god, what));
        }
        let shown = |v: &[[f64; 2]]| {
            let of = |i: usize| median(v.iter().map(|x| x[i]).collect());
            format!("{:.1} ({:.1})", of(0), of(1))
        };
        println!(
            "| {} | {} | {} | {} | {} |",
            state.links.len(),
            shown(&cases[0]),
            shown(&cases[1]),
            shown(&cases[2]),
            shown(&edits)
        );
    }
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
    for n in 0..200 {
        let to = [(own(BODIES[0]), Some(1)), (header.zone, None)][n as usize % 2];
        took.push(push(Actor::Soul(soul(1)), carry(header, n, to, false)));
    }
    println!(
        "whole archiver, {name}, {nodes} nodes, {links} links: one carry {:.1} µs",
        median(took)
    );
}

fn main() {
    let facts = std::env::args()
        .nth(1)
        .map(|path| std::fs::read_to_string(path).expect("the facts"));
    // Each world made afresh, as each history starts from a world nothing has saved yet.
    let make = |eden: bool| {
        if eden {
            let im =
                import_eden::load(facts.as_deref().expect("the facts")).expect("the facts load");
            let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
            let kinds = header.kinds[..3].to_vec();
            ("Eden", header, im.tree, kinds)
        } else {
            let w = script::world(2, 5, None);
            let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
            ("scripted", w.header.clone(), w.tree, kinds.to_vec())
        }
    };
    let eden: Vec<bool> = std::iter::once(false)
        .chain(facts.is_some().then_some(true))
        .collect();
    for e in eden.iter().copied() {
        for seed in 1..=4 {
            let (name, header, tree, kinds) = make(e);
            let made = archived(seed, &header, tree, kinds, 400).expect("archived");
            println!("{name}, history {seed}: {} {:?}", made.sum, made.rows);
        }
    }
    let worlds: Vec<_> = eden.iter().copied().map(make).collect();
    for (name, header, tree, kinds) in &worlds {
        table(name, header, tree, &kinds[1]);
    }
    println!();
    for (name, header, tree, kinds) in worlds {
        whole(name, &header, tree, &kinds[1]);
    }
    let w = script::world(200, 90, None);
    let kind = w.kinds["souls:cup"].clone();
    whole("made up", &w.header, w.tree, &kind);
}
