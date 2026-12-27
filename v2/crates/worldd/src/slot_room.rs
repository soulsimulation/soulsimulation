//! #11380: an edit leaves no more things in a slot than it holds. A Soul's put into a full one is refused
//! `slot-occupied` (`sim::forms::amounts`); a creator's place there was not, and two things stood in each other from then
//! on, a fault the world's auditor named on every pass (`slot-over-full`).
//!
//! - **Counted when the whole edit is done**: what it takes away, or moves to another slot, makes room for what it puts
//!   there, in whatever order it names them.
//! - **Only what the edit makes worse.** One that leaves a slot no fuller than it was goes through, so a slot that was too
//!   full before this rule can be emptied one thing at a time.
//! - **How many** is what the auditor and a Soul's put go by: the thing's own slots field ([`slot_most`]), else its kind's
//!   entry, else one.

use crate::edit_places::entry_of;
use replica::edit::{Edit, Op, Ref, Refused};
use replica::encode::Value;
use replica::ids::Id;
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use replica::world_model::show;
use sim::ground::scene::{F_SLOTS, slot_most};
use std::collections::BTreeMap;

/// The free slots a refusal names at most.
const NAMED: usize = 3;

/// Where the edit leaves a thing: in what, in which slot, and by which operation.
type Stands = (Ref, Option<u64>, usize);

/// What the edit does to the slots of the world as it is in `tree`.
struct Batch<'a> {
    tree: &'a Tree,
    entries: &'a Json,
    /// The kind and fields of each thing it places.
    placed: BTreeMap<u64, (&'a str, &'a BTreeMap<u64, Value>)>,
    /// The slots fields it sets.
    listed: BTreeMap<Ref, &'a Value>,
    /// Where it leaves each thing it places or moves; none for one it takes away.
    stands: BTreeMap<Ref, Option<Stands>>,
    /// How many of those it leaves in each slot, and the last operation that puts one there.
    put: BTreeMap<(Ref, u64), (u64, usize)>,
}

impl<'a> Batch<'a> {
    fn of(edit: &'a Edit, entries: &'a Json, tree: &'a Tree) -> Batch<'a> {
        let mut b = Batch {
            tree,
            entries,
            placed: BTreeMap::new(),
            listed: BTreeMap::new(),
            stands: BTreeMap::new(),
            put: BTreeMap::new(),
        };
        for (i, op) in edit.ops.iter().enumerate() {
            match op {
                Op::Place {
                    name,
                    kind,
                    parent,
                    at,
                    fields,
                    ..
                } => {
                    b.placed.insert(*name, (kind.as_str(), fields));
                    let stands = Some((*parent, at.slot, i));
                    b.stands.insert(Ref::New(*name), stands);
                }
                // A move keeps the thing in what it is in; its slot is the one the move states.
                Op::Move { node, at } => {
                    let of = match (b.stands.get(node), node) {
                        (Some(s), _) => s.map(|(of, ..)| of),
                        (None, Ref::Node(id)) => (tree.handle(*id))
                            .and_then(|h| tree.node(h)?.parent())
                            .map(Ref::Node),
                        (None, Ref::New(_)) => None,
                    };
                    if let Some(of) = of {
                        b.stands.insert(*node, Some((of, at.slot, i)));
                    }
                }
                Op::Remove { node } => {
                    b.stands.insert(*node, None);
                }
                Op::Set {
                    node,
                    field: F_SLOTS,
                    to,
                } => {
                    b.listed.insert(*node, to);
                }
                _ => {}
            }
        }
        for (of, slot, op) in b.stands.values().flatten() {
            if let Some(k) = slot {
                let (n, last) = b.put.entry((*of, *k)).or_insert((0, *op));
                *n += 1;
                *last = (*last).max(*op);
            }
        }
        b
    }

    /// The things in slot `k` of `of` before the edit.
    fn held(&self, of: Ref, k: u64) -> Vec<Id> {
        let Ref::Node(id) = of else { return Vec::new() };
        let t = self.tree;
        let children = t.handle(id).and_then(|h| t.children(h));
        (children.unwrap_or(&[]).iter())
            .filter_map(|c| t.node(*c))
            .filter(|c| c.slot() == Some(k))
            .map(|c| c.id())
            .collect()
    }

    /// How many are in slot `k` of `of` after it.
    fn after(&self, of: Ref, k: u64) -> u64 {
        let stay = (self.held(of, k).iter())
            .filter(|id| !self.stands.contains_key(&Ref::Node(**id)))
            .count();
        stay as u64 + self.put.get(&(of, k)).map_or(0, |(n, _)| *n)
    }

    fn kind_of(&self, of: Ref) -> Option<(String, &'a BTreeMap<u64, Value>)> {
        match of {
            Ref::New(n) => self.placed.get(&n).map(|(k, f)| ((*k).to_owned(), *f)),
            Ref::Node(id) => {
                let n = self.tree.node(self.tree.handle(id)?)?;
                Some((n.kind().as_str().to_owned(), n.fields()))
            }
        }
    }

    /// The slots of `of` as the entry it goes by states them: each one's name and what it says, slot 1 first.
    fn stated(&self, of: Ref) -> Option<Vec<(String, Json)>> {
        let (kind, fields) = self.kind_of(of)?;
        let entry = entry_of(self.tree, self.entries, &kind, fields)?;
        Some(entry.get("slots")?.obj()?.to_vec())
    }

    /// How many slot `k` of `of` holds, whose entry states `stated`.
    fn most(&self, of: Ref, k: u64, stated: &[(String, Json)]) -> u64 {
        let own = || self.kind_of(of)?.1.get(&F_SLOTS);
        let listed = self.listed.get(&of).copied().or_else(own);
        let entry = || match nth(stated, k)?.1.get("most")? {
            Json::Int(n) => u64::try_from(*n).ok(),
            _ => None,
        };
        let most = listed.and_then(|v| slot_most(v, k)).or_else(entry);
        most.unwrap_or(1).max(1)
    }
}

/// Slot `k` of those an entry states; slots are numbered from 1, in its order.
fn nth(stated: &[(String, Json)], k: u64) -> Option<&(String, Json)> {
    stated.get(usize::try_from(k).ok()?.checked_sub(1)?)
}

/// Refuses `slot-occupied` an edit that would leave more things in a slot than it holds and than were in it, with the
/// slots of the same thing that are free and take the like.
pub(crate) fn within(edit: &Edit, entries: &Json, tree: &Tree) -> Result<(), Refused> {
    let batch = Batch::of(edit, entries, tree);
    for (&(of, k), &(_, op)) in &batch.put {
        let after = batch.after(of, k);
        if after < 2 || after <= batch.held(of, k).len() as u64 {
            continue;
        }
        let stated = batch.stated(of).unwrap_or_default();
        let most = batch.most(of, k, &stated);
        if after <= most {
            continue;
        }
        // A slot takes the like when it says the same of what goes in it.
        let takes = |s: &(String, Json)| ["admits", "kinds"].map(|key| s.1.get(key).cloned());
        let like = nth(&stated, k).map(takes);
        let free: Vec<String> = (1..)
            .zip(&stated)
            .filter(|(n, s)| {
                let room = || batch.after(of, *n) < batch.most(of, *n, &stated);
                *n != k && Some(takes(s)) == like && room()
            })
            .map(|(n, (name, _))| format!("{n} ({name})"))
            .take(NAMED)
            .collect();
        let name = nth(&stated, k).map_or(String::new(), |(name, _)| format!(" ({name})"));
        let of = match of {
            Ref::Node(id) => show(id),
            Ref::New(_) => "a thing this edit places".to_owned(),
        };
        let things = if most == 1 { "thing" } else { "things" };
        let next = match free.is_empty() {
            true => "put it in another thing, or on a surface".to_owned(),
            false => format!(
                "put it in a free slot ({}), or on a surface",
                free.join(", ")
            ),
        };
        return Err(Refused {
            op: Some(op),
            name: "slot-occupied",
            detail: format!(
                "slot {k}{name} of {of} holds {most} {things} and this edit would leave {after} in it; next: {next}, \
                 or take out what is there"
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkers::toggles;
    use replica::effects::Actor;
    use replica::encode::Name;
    use replica::pose::{Quat, Support, Vec3};
    use replica::world_model::Audience;

    fn spot(slot: Option<u64>, x: i64) -> replica::edit::Spot {
        replica::edit::Spot {
            slot,
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        }
    }

    fn place(name: u64, kind: &str, parent: Ref, slot: Option<u64>, rows: Option<Value>) -> Op {
        Op::Place {
            name,
            kind: Name::new(kind).expect("a kind"),
            parent,
            at: spot(slot, 0),
            audience: Audience::Everyone,
            fields: rows.map(|r| (F_SLOTS, r)).into_iter().collect(),
        }
    }

    /// `ops` on `tree`, judged: how it is refused, if it is.
    fn judged(tree: &Tree, entries: &Json, ops: Vec<Op>) -> Result<(), (Option<usize>, String)> {
        let edit = Edit {
            intent: Id::new(replica::ids::Scope([1; 16]), 1).expect("an id"),
            actor: Actor::World,
            planned: 0,
            ops,
            claim: None,
        };
        within(&edit, entries, tree).map_err(|r| {
            assert_eq!(r.name, "slot-occupied");
            assert!(r.detail.contains("; next: "), "{}", r.detail);
            (r.op, r.detail)
        })
    }

    /// A made-up rack: a shelf for one, a rail for three, a shelf like the first, a seat, and a place for jugs only.
    const RACK: &str = r#"{ "test:rack": { "slots": {
        "left": { "admits": "thing", "most": 1 }, "rail": { "admits": "thing", "most": 3 },
        "right": { "admits": "thing", "most": 1 }, "rest": { "admits": "body", "most": 1 },
        "jugs": { "admits": "thing", "kinds": ["test:jug"], "most": 1 } } } }"#;

    #[test]
    fn i11380_a_thing_placed_with_what_goes_in_it_takes_as_many_as_it_holds() {
        let w = toggles::World::build(1, 1, 0);
        let entries = replica::rules::json::parse(RACK).expect("the rack");
        let (tree, zone) = (w.replica.tree(), Ref::Node(w.pairs[0].0));
        let rack = |rows| place(1, "test:rack", zone, None, rows);
        let with = |rows: Option<Value>, slots: &[u64]| {
            let mut ops = vec![rack(rows)];
            for (n, k) in (2..).zip(slots) {
                ops.push(place(n, "test:tin", Ref::New(1), Some(*k), None));
            }
            judged(tree, &entries, ops)
        };
        assert_eq!(with(None, &[1, 2, 2, 2, 3]), Ok(()));
        let (op, said) = with(None, &[1, 2, 1]).expect_err("two on the left");
        assert_eq!(op, Some(3), "the one too many");
        let want = "slot 1 (left) of a thing this edit places holds 1 thing and this edit would leave 2 in it; next: \
                    put it in a free slot (2 (rail), 3 (right)), or on a surface, or take out what is there";
        assert_eq!(said, want);
        let (_, said) = with(None, &[1, 1, 2, 2, 2, 3]).expect_err("no room left");
        assert!(said.contains("; next: put it in another thing"), "{said}");
        assert!(with(None, &[2, 2, 2, 2]).is_err(), "a fourth on the rail");
        // The thing's own rows are what counts: this one holds two on the left.
        let own = Value::Array(vec![Value::Array(
            [1, 0, 0, 0, 0, 2].map(replica::sky::int).to_vec(),
        )]);
        assert_eq!(with(Some(own.clone()), &[1, 1]), Ok(()));
        assert!(with(Some(own.clone()), &[1, 1, 1]).is_err());
        // And the rows the same edit gives it.
        let ops = vec![
            rack(None),
            place(2, "test:tin", Ref::New(1), Some(1), None),
            place(3, "test:tin", Ref::New(1), Some(1), None),
            Op::Set {
                node: Ref::New(1),
                field: F_SLOTS,
                to: own,
            },
        ];
        assert_eq!(judged(tree, &entries, ops), Ok(()));
    }

    /// A body with two things in each of its hands, where one holds one: what stood there before this rule.
    #[test]
    fn i11380_an_edit_is_counted_whole_and_only_for_what_it_makes_worse() {
        let mut w = toggles::World::build(1, 1, 0);
        w.overfill_hands();
        let (tree, body) = (w.replica.tree(), w.pairs[0].0);
        let h = tree.handle(body).expect("the body");
        let held = |k: u64| -> Vec<Ref> {
            let children = tree.children(h).expect("its things").iter();
            let nodes = children.filter_map(|c| tree.node(*c));
            let of = nodes.filter(|n| n.slot() == Some(k));
            of.map(|n| Ref::Node(n.id())).collect()
        };
        let (one, two) = (held(1), held(2));
        assert_eq!((one.len(), two.len()), (2, 2));
        let entries = Json::Obj(Vec::new());
        let ok = |ops: Vec<Op>| judged(tree, &entries, ops);
        let tin = |n, k| place(n, "test:tin", Ref::Node(body), Some(k), None);
        let out = |node: Ref| Op::Remove { node };
        let to = |node: Ref, k, x| Op::Move {
            node,
            at: spot(Some(k), x),
        };
        // No fuller than it was: one out; one out and one in, in either order; one moved within its slot.
        assert_eq!(ok(vec![out(one[0])]), Ok(()));
        assert_eq!(ok(vec![tin(1, 1), out(one[0])]), Ok(()));
        assert_eq!(ok(vec![out(one[0]), tin(1, 1)]), Ok(()));
        assert_eq!(ok(vec![to(one[0], 1, 5_000)]), Ok(()));
        // Emptied and filled again, and one moved to a free slot.
        assert_eq!(ok(vec![tin(1, 1), out(one[0]), out(one[1])]), Ok(()));
        assert_eq!(ok(vec![to(one[0], 7, 0)]), Ok(()));
        // Fuller: one more, one moved over from the other hand, and two into a free slot.
        let (op, said) = ok(vec![out(two[0]), tin(1, 1)]).expect_err("three");
        assert_eq!(op, Some(1));
        assert!(
            said.contains("holds 1 thing and this edit would leave 3"),
            "{said}"
        );
        assert!(ok(vec![to(two[0], 1, 0)]).is_err());
        assert!(ok(vec![to(one[0], 7, 0), to(two[0], 7, 0)]).is_err());
        // Put in and taken out again by the same edit: nothing is left there.
        assert_eq!(ok(vec![tin(1, 7), out(Ref::New(1)), tin(2, 7)]), Ok(()));
    }
}
