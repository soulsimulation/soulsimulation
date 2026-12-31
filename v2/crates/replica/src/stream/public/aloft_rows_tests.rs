//! #8908: an effect that takes nodes out or moves a subtree is told row by row, and its rows are the whole
//! projection's, in worlds of mixed audiences, flights whose root is not public, links into flights and timers on
//! flying nodes.
use super::*;
use crate::effects::{
    Actor, Cause, ChangeRec, Effect, Envelope, FIXTURE_HEADER, Rest, TimerRec, fixture_bytes,
};
use crate::ids::Scope;
use crate::pose::{Frame, Quat, Support, Vec3};
use crate::views::Redactions;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn pick(&mut self, of: &[Id]) -> Option<Id> {
        (!of.is_empty()).then(|| of[self.below(of.len())])
    }
}

fn pose(node: Id, slot: Option<u64>) -> Pose {
    Pose {
        frame: Frame { node, slot },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: slot.map_or(
            Support::Surface {
                surface: node,
                height: 0,
            },
            |_| Support::Slot,
        ),
    }
}

/// One candidate effect on `state`: what the history might do next; the state refuses many.
fn propose(r: &mut Rng, header: &Header, kind: &Name, state: &State, n: &mut u64) -> Effect {
    let mut id = || {
        *n += 1;
        Id::new(Scope([0x7a; 16]), *n).unwrap()
    };
    let private = Audience::Of(Id::new(Scope([0x7b; 16]), 1).unwrap());
    let audience = |r: &mut Rng| {
        if r.below(4) == 0 {
            private
        } else {
            Audience::Everyone
        }
    };
    let live: Vec<Id> = state.nodes.keys().copied().collect();
    let flying: Vec<Id> = state.in_flight.keys().copied().collect();
    let of = |i: &Id| {
        state
            .nodes
            .get(i)
            .map_or(Audience::Everyone, |n| n.audience)
    };
    let mark = Id::new(Scope([0x5a; 16]), 1).unwrap();
    let (node, aud, body) = match r.below(20) {
        0..=2 => {
            let parent = r.pick(&live).unwrap();
            let a = audience(r);
            let mut fields = BTreeMap::new();
            if r.below(3) == 0 {
                fields.insert(900, Value::Map(BTreeMap::from([(21, mark.to_value())])));
            }
            let make = Change::Create {
                node: id(),
                kind: kind.clone(),
                pose: pose(parent, None),
                audience: a,
                fields,
            };
            (parent, a, Body::Changes(vec![rec(make)]))
        }
        3 | 4 => {
            // A link between two nodes, either end owning it; now and then to a flying node.
            let a = r.pick(&live).unwrap();
            let b = match r.pick(&flying) {
                Some(f) if r.below(3) == 0 => {
                    let ns: Vec<Id> = state.in_flight[&f].nodes.keys().copied().collect();
                    r.pick(&ns).unwrap()
                }
                _ => r.pick(&live).unwrap(),
            };
            let la = audience(r);
            let owner = if r.below(2) == 0 {
                End::First
            } else {
                End::Second
            };
            let ends = if owner == End::First { [a, b] } else { [b, a] };
            let link = Change::Link {
                link: id(),
                ty: Name::new("souls:member").unwrap(),
                ends,
                owner,
                audience: la,
            };
            (a, la, Body::Changes(vec![rec(link)]))
        }
        5 => {
            let node = r.pick(&live).unwrap();
            let rec = if r.below(3) == 0 && !state.timers.is_empty() {
                let ts: Vec<Id> = state.timers.keys().copied().collect();
                let timer = r.pick(&ts).unwrap();
                let node = state.timers[&timer].node;
                return effect(
                    state,
                    node,
                    of(&node),
                    Body::Timers(vec![TimerRec::Clear { timer }]),
                );
            } else {
                TimerRec::Set {
                    timer: id(),
                    due: 1_000,
                    name: Name::new("souls:wake").unwrap(),
                }
            };
            (node, of(&node), Body::Timers(vec![rec]))
        }
        6 => {
            let node = r.pick(&live).unwrap();
            (
                node,
                of(&node),
                Body::Changes(vec![rec(Change::Remove { node })]),
            )
        }
        12 => {
            // A public definition of a kind at the root.
            let make = Change::Create {
                node: id(),
                kind: Name::new(&crate::kinds::defined::kind().0).unwrap(),
                pose: pose(state.root, None),
                audience: Audience::Everyone,
                fields: BTreeMap::from([(1, Value::Text(Name::new(DEFINED).unwrap()))]),
            };
            (
                state.root,
                Audience::Everyone,
                Body::Changes(vec![rec(make)]),
            )
        }
        13 => {
            // A thing of the defined kind: refused while no definition stands at the root.
            let parent = r.pick(&live).unwrap();
            let a = audience(r);
            let make = Change::Create {
                node: id(),
                kind: Name::new(DEFINED).unwrap(),
                pose: pose(parent, None),
                audience: a,
                fields: BTreeMap::new(),
            };
            (parent, a, Body::Changes(vec![rec(make)]))
        }
        14 => {
            // Two changes, the second taking out what the first wrote at.
            let x = r.pick(&live).unwrap();
            let first = if r.below(2) == 0 {
                Change::Create {
                    node: id(),
                    kind: kind.clone(),
                    pose: pose(x, None),
                    audience: of(&x),
                    fields: BTreeMap::new(),
                }
            } else {
                Change::Link {
                    link: id(),
                    ty: Name::new("souls:member").unwrap(),
                    ends: [x, r.pick(&live).unwrap()],
                    owner: End::First,
                    audience: of(&x),
                }
            };
            let gone = Change::Remove { node: x };
            (x, of(&x), Body::Changes(vec![rec(first), rec(gone)]))
        }
        15 => {
            // An arrival from another zone, carrying its subtree as a create and a link.
            let parent = r.pick(&live).unwrap();
            let a = audience(r);
            let made = id();
            let carried = vec![
                rec(Change::Create {
                    node: made,
                    kind: kind.clone(),
                    pose: pose(parent, None),
                    audience: a,
                    fields: BTreeMap::new(),
                }),
                rec(Change::Link {
                    link: id(),
                    ty: Name::new("souls:member").unwrap(),
                    ends: [made, r.pick(&live).unwrap()],
                    owner: End::First,
                    audience: a,
                }),
            ];
            let arrive = TransferRec::Arrive {
                transfer: id(),
                carried,
            };
            (parent, a, Body::Transfer(arrive))
        }
        7 | 17..=19 if !flying.is_empty() => {
            let t = r.pick(&flying).unwrap();
            let f = &state.in_flight[&t];
            let root = f.nodes[&f.root].audience;
            let from = f.nodes[&f.root].parent.unwrap_or(state.root);
            let rec = match r.below(4) {
                0 => TransferRec::Return {
                    transfer: t,
                    reason: Name::new("souls:refused").unwrap(),
                },
                1 => TransferRec::Settle { transfer: t },
                _ => {
                    return effect(
                        state,
                        f.pose.frame.node,
                        root,
                        Body::Transfer(TransferRec::Arrive {
                            transfer: t,
                            carried: Vec::new(),
                        }),
                    );
                }
            };
            (from, root, Body::Transfer(rec))
        }
        _ => {
            let node = r.pick(&live).unwrap();
            let to = r.pick(&live).unwrap();
            // Now and then to another zone, so that it only settles here.
            let zone = if r.below(5) == 0 {
                Id::new(Scope([0x7e; 16]), 1).unwrap()
            } else {
                header.zone
            };
            let leave = TransferRec::Leave {
                transfer: id(),
                node,
                lineage: header.lineage,
                zone,
                pose: pose(to, (r.below(2) == 0).then_some(1)),
            };
            (node, of(&node), Body::Transfer(leave))
        }
    };
    effect(state, node, aud, body)
}

/// The kind a history's definitions name.
const DEFINED: &str = "test:made@1";

fn rec(change: Change) -> ChangeRec {
    ChangeRec {
        change,
        rest: Rest::new(),
    }
}

fn effect(state: &State, node: Id, audience: Audience, body: Body) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: state.next,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    }
}

/// Each accepted effect of `seed`'s history, `steps` candidates long: the rows told alone are the whole
/// projection's. The counts of transfers and removes told alone, by sort.
fn history(seed: u64, steps: usize, redactions: &Redactions) -> BTreeMap<&'static str, usize> {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let root = header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap();
    let kind = header.kinds.iter().find(|k| *k != root).unwrap().clone();
    // As the archiver works it out: projected, scrubbed, then checked again.
    let whole = |s: &State| {
        let v = redactions.scrub(project(&header, s)?);
        validate_projection(&header, &v)?;
        Ok::<_, Refusal>(v)
    };
    let mut state = State::start(header.zone, root.clone());
    let mut before = whole(&state).unwrap();
    let mut p = Projection::new(&header, &state, before.clone()).unwrap();
    let (mut r, mut n, mut told_alone) = (Rng(seed | 1), 0, BTreeMap::new());
    for _ in 0..steps {
        let e = propose(&mut r, &header, &kind, &state, &mut n);
        let mut after_state = state.clone();
        if after_state.apply_entry(&header, &e).is_err() {
            continue;
        }
        let told = touched(&e, &state).and_then(|t| p.rows(&header, &after_state, redactions, &t));
        let Ok(after) = whole(&after_state) else {
            assert!(
                told.is_none(),
                "seed {seed}: told alone where the whole refuses"
            );
            // A producer stops at the refusal; the history goes on without the effect.
            *told_alone.entry("refused").or_default() += 1;
            continue;
        };
        let private = |a: Audience| a != Audience::Everyone;
        let flight = match &e.body {
            Body::Transfer(r) => state.in_flight.get(&r.transfer()),
            _ => None,
        };
        let sort = match &e.body {
            Body::Transfer(TransferRec::Leave { .. }) => "leave",
            Body::Transfer(TransferRec::Arrive { carried, .. }) if !carried.is_empty() => {
                "carried arrive"
            }
            Body::Transfer(TransferRec::Arrive { .. }) => "arrive",
            Body::Transfer(TransferRec::Return { .. }) => "return",
            Body::Transfer(TransferRec::Settle { .. }) => "settle",
            Body::Changes(cs) if cs.len() == 2 => match cs[0].change {
                Change::Create { .. } => "create, remove",
                _ => "link, remove",
            },
            Body::Changes(cs) if matches!(cs[0].change, Change::Remove { .. }) => "remove",
            _ => "other",
        };
        if told.is_some() {
            *told_alone.entry(sort).or_default() += 1;
            let f = flight.filter(|_| matches!(sort, "arrive" | "settle"));
            if let Some(f) = f {
                if sort == "arrive" && f.nodes.get(&f.root).is_some_and(|n| private(n.audience)) {
                    *told_alone.entry("arrive, private root").or_default() += 1;
                }
                let under = state.nodes.get(&f.pose.frame.node);
                if sort == "arrive" && under.is_some_and(|n| private(n.audience)) {
                    *told_alone.entry("arrive under private").or_default() += 1;
                }
                let reached = |l: &LinkState| {
                    l.ends
                        .iter()
                        .any(|i| f.nodes.get(i).is_some_and(|n| private(n.audience)))
                };
                if sort == "settle" && state.links.values().any(reached) {
                    *told_alone.entry("settle, private end").or_default() += 1;
                }
            }
        } else if sort != "other" {
            *told_alone.entry("whole").or_default() += 1;
            let by = match sort {
                "leave" => "whole: leave",
                "arrive" => "whole: arrive",
                "settle" => "whole: settle",
                "remove" => "whole: remove",
                _ => "whole: other",
            };
            *told_alone.entry(by).or_default() += 1;
        }
        let opaque = |v: &Value| !arr(&map(v).unwrap()[&8]).unwrap().is_empty();
        if opaque(&after) {
            *told_alone.entry("opaque").or_default() += 1;
        }
        let rows = told.unwrap_or_else(|| p.whole(&header, &after_state, after.clone()).unwrap());
        let mut a = map(&after).unwrap().clone();
        let mut b = map(&before).unwrap().clone();
        a.remove(&1);
        b.remove(&1);
        assert_eq!(
            p.changes(&rows),
            a != b,
            "seed {seed}: changes after {:?}",
            e.body
        );
        p.commit(rows);
        assert_eq!(
            p.value().unwrap(),
            after,
            "seed {seed}: value after {:?}",
            e.body
        );
        assert_eq!(p.digest(), digest(&after).unwrap(), "seed {seed}: digest");
        assert_eq!(
            p.observe().unwrap(),
            observation_delta(&header, &before, &after).unwrap(),
            "seed {seed}: delta"
        );
        before = after;
        state = after_state;
    }
    told_alone
}

/// An arrival that hangs another flight deeper (#8908's read): a chain n1..n32 and m1..m14 under the root; n20
/// leaves (flight B), then n2 with n3..n19 leaves for m14 (flight A) and arrives there. B's chain, through n19, is
/// now too deep for a public projection: the whole refuses, and the rows are never told alone.
#[test]
fn an_arrival_that_lengthens_another_flight_s_chain_is_not_told_alone() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let root_kind = header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap();
    let kind = header
        .kinds
        .iter()
        .find(|k| *k != root_kind)
        .unwrap()
        .clone();
    let id = |c: char, k: u64| Id::new(Scope([c as u8; 16]), k).unwrap();
    let mut state = State::start(header.zone, root_kind.clone());
    let apply = |state: &mut State, node: Id, body: Body| {
        let e = effect(state, node, Audience::Everyone, body);
        let before = state.clone();
        state.apply_entry(&header, &e).unwrap();
        (e, before)
    };
    for (c, n) in [('n', 32), ('m', 14)] {
        let mut parent = header.zone;
        for k in 1..=n {
            let make = Change::Create {
                node: id(c, k),
                kind: kind.clone(),
                pose: pose(parent, None),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            };
            apply(&mut state, parent, Body::Changes(vec![rec(make)]));
            parent = id(c, k);
        }
    }
    let leave = |transfer: Id, node: Id, to: Id| {
        Body::Transfer(TransferRec::Leave {
            transfer,
            node,
            lineage: header.lineage,
            zone: header.zone,
            pose: pose(to, None),
        })
    };
    let (b, a) = (id('t', 1), id('t', 2));
    apply(&mut state, id('n', 20), leave(b, id('n', 20), header.zone));
    apply(&mut state, id('n', 2), leave(a, id('n', 2), id('m', 14)));
    let p = Projection::new(&header, &state, project(&header, &state).unwrap()).unwrap();
    let arrive = Body::Transfer(TransferRec::Arrive {
        transfer: a,
        carried: Vec::new(),
    });
    let (e, before) = apply(&mut state, id('m', 14), arrive);
    let refused = project(&header, &state).unwrap_err();
    assert_eq!(refused.detail, "public frame depth");
    let redactions = Redactions::default();
    let told = touched(&e, &before).and_then(|t| p.rows(&header, &state, &redactions, &t));
    assert!(told.is_none(), "told alone where the whole refuses");
}

fn all_told(redactions: &Redactions) {
    let mut sum: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 1..=12 {
        for (k, v) in history(seed, 400, redactions) {
            *sum.entry(k).or_default() += v;
        }
    }
    println!("{sum:?}");
    for sort in [
        "leave",
        "arrive",
        "return",
        "settle",
        "remove",
        "opaque",
        "whole",
        "carried arrive",
        "create, remove",
        "link, remove",
        "arrive, private root",
        "arrive under private",
        "settle, private end",
    ] {
        assert!(sum.get(sort).is_some_and(|n| *n > 0), "{sort}: {sum:?}");
    }
}

#[test]
fn transfers_and_removes_are_told_row_by_row_as_the_whole_projection() {
    all_told(&Redactions::default());
}

#[test]
fn transfers_and_removes_are_told_row_by_row_with_a_reference_redacted() {
    all_told(&Redactions::new([Id::new(Scope([0x5a; 16]), 1).unwrap()]));
}
