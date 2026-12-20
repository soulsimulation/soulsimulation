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
    println!(
        "per effect ms: tree apply (part) {:.2}, state clone {:.2}, state apply {:.2}, touched+rows {:.3}, commit+observe+digest {:.2}",
        median(tt), median(tc), median(ta), median(tr), median(to)
    );
}
