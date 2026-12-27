//! A thing that is a doorway by itself (#11141, `geometry.doorway`, [`Gateway`]): a garden gate, a field gate. One on the
//! open ground has a doorway of its own there, as a gate in a wall has: a link from the thing to the ground, its row on
//! the thing and in its frame, and the thing the door that stands in it. So a shut one stops a body without hands, any
//! other walks through as through a house's door, nobody walks into its posts, and its doorway goes where it goes.
//!
//! - **With the thing.** The edit that places one brings its doorway ([`with_gateways`]), so one undo takes both back.
//! - **Set in a hedge**, or anything else that stands up along its line, it has its opening there in the same edit
//!   ([`sim::borders::opened_for`]), whichever of the two comes first; an opening its creator said stays as it is. The
//!   opening stays when the gate is taken away or set elsewhere.
//! - **One that stood before its kind had the word** gets it at the world's next start ([`given`]); where that would
//!   leave a Soul in the way, at a start that finds nobody there. A hedge from before then, which gets its boxes at a start
//!   too, has its opening round it by the same start ([`opened_at_start`]).
//! - **Its state is its own.** The row names the field that says whether it is open, after the seven values every
//!   doorway's row has (`sim::links::opens_by`).
//! - **On the open ground alone.** One in a house, or in another thing, stays a thing with its box, open or shut.

use super::{Bodies, IN_IT, Looks, called, of_kinds, part_of, set_by_world, stands, stood};
use replica::edit::{Edit, Op, Ref};
use replica::effects::{Actor, Cause, Change, Effect, Header, Refusal};
use replica::encode::{Name, Value};
use replica::ids::{Id, Scope, sha256};
use replica::kinds::defined;
use replica::kinds::sizes::Size;
use replica::kinds::ways::{Border, Gateway};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{Handle, NodeRef, Tree};
use replica::world_model::{End, plain};
use sim::borders::F_OPENINGS;
use sim::edit::safety::Who;
use sim::ground::scene::{DOORWAY, F_DOORWAYS, F_LINE, F_OPEN_DOOR_LINK, F_SOLIDS};
use std::collections::{BTreeMap, BTreeSet};

/// How often a start looks at the gates it gives a doorway: each look leaves out those somebody stands in the way of.
const LOOKS: usize = 4;

/// The row of the doorway of a gate of `kind`, after its link: in the gate's middle, as wide and as high as it is.
fn row(kind: &str, gate: &Gateway) -> Vec<Value> {
    let kind = Name::new(plain(kind)).map_or(Value::Uint(0), Value::Text);
    let mm = |v: i64| Value::Uint(v.unsigned_abs());
    let (width, high, opens) = (mm(gate.width), mm(gate.high), Value::Uint(gate.opens));
    // Its middle and its turn, in the gate's own frame.
    vec![kind, mm(0), mm(0), mm(0), width, high, opens]
}

/// Where a node at `position` stands on the plan, mm.
fn plan(position: Vec3) -> [i64; 2] {
    [position.x / 1000, position.z / 1000]
}

/// `batch` with the doorway of each gate it places on the open ground `ground`, but for one it brings a doorway for, and
/// with the openings that its gates and its hedges need ([`with_openings`]). Under a build claim neither is added: the
/// ground lies in no claim. The world's next start gives such a gate its doorway.
pub fn with_gateways(batch: &mut Edit, entries: &Json, tree: &Tree, ground: Id) {
    if batch.claim.is_some() {
        return;
    }
    // The kinds this batch defines.
    let made: BTreeMap<String, _> = batch
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { kind, fields, .. } if defined::is_definition(kind.as_str()) => {
                let full = defined::named(fields)?;
                match fields.get(&defined::ENTRY) {
                    Some(Value::Bytes(b)) => Some((full.to_owned(), defined::stored(full, b)?)),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    let own = |kind: &str| {
        let own = made.get(kind).cloned();
        own.or_else(|| defined::defined_named(tree, kind))
    };
    let gateway = |kind: &str, fields: &BTreeMap<u64, Value>| {
        let read = |entry: &Json| Gateway::read(entry).ok().flatten();
        match entries.get(import_eden::entry_name(kind, fields)) {
            Some(entry) => read(entry),
            None => read(&own(kind)?.entry),
        }
    };
    let border = |kind: &str, fields: &BTreeMap<u64, Value>| {
        let read = |entry: &Json| stands(entry).ok().flatten();
        match entries.get(import_eden::entry_name(kind, fields)) {
            Some(entry) => read(entry),
            None => read(&own(kind)?.entry),
        }
    };
    with_openings(batch, tree, ground, (&gateway, &border));
    let brought: Vec<Ref> = batch
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Link { door, .. } => *door,
            Op::Doorway { door, .. } => Some(*door),
            _ => None,
        })
        .collect();
    let mut next = batch
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { name, .. } | Op::Doorway { name, .. } | Op::Link { name, .. } => {
                Some(*name)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let mut links = Vec::new();
    for op in &mut batch.ops {
        let Op::Place {
            name,
            kind,
            parent,
            at,
            fields,
            ..
        } = op
        else {
            continue;
        };
        if *parent != Ref::Node(ground) || at.slot.is_some() || fields.contains_key(&F_LINE) {
            continue;
        }
        let Some(gate) = gateway(kind.as_str(), fields) else {
            continue;
        };
        let door = Ref::New(*name);
        let Some(ty) = Name::new(DOORWAY).filter(|_| !brought.contains(&door)) else {
            continue;
        };
        // What a copy of one says of the doorway that the other stands in is not this one's.
        fields.remove(&F_DOORWAYS);
        fields.remove(&F_OPEN_DOOR_LINK);
        next += 1;
        links.push(Op::Link {
            name: next,
            ty,
            ends: [door, Ref::Node(ground)],
            owner: End::First,
            field: F_DOORWAYS,
            row: row(kind.as_str(), &gate),
            door: Some(door),
            bare: false,
        });
    }
    batch.ops.extend(links);
}

/// How far from the line of what has `border` the middle of a gate still stands in it, mm ([`IN_IT`]).
fn reach(border: &Border) -> i64 {
    IN_IT.max(border.thick / 2)
}

/// What a thing's kind says, read from the kind's name and the thing's fields.
type Says<'a, T> = &'a dyn Fn(&str, &BTreeMap<u64, Value>) -> Option<T>;

/// `batch` with an opening in each hedge, or other thing that stands up along its line, where a gate stands in it: for
/// each gate the batch places or moves, and for each such thing it lays, with each gate there. One that was there before
/// has the world's own boxes already, or it is left: a start decides what becomes of that ([`super::stand_up`]).
fn with_openings(
    batch: &mut Edit,
    tree: &Tree,
    ground: Id,
    (gateway, border): (Says<'_, Gateway>, Says<'_, Border>),
) {
    let on_it = |id: &Id| {
        let n = tree.handle(*id).and_then(|h| tree.node(h))?;
        (n.parent() == Some(ground)).then_some(n)
    };
    // The gates of the batch, and those there: where each stands by the end of it, and how wide it is.
    let mut fresh = Vec::new();
    let (mut gone, mut removed) = (BTreeSet::new(), BTreeSet::new());
    let mut lays = false;
    for op in &batch.ops {
        match op {
            Op::Place {
                kind,
                parent,
                at,
                fields,
                ..
            } if *parent == Ref::Node(ground) => {
                let (kind, line) = (kind.as_str(), fields.contains_key(&F_LINE));
                lays |= line && border(kind, fields).is_some();
                if let Some(g) = gateway(kind, fields).filter(|_| !line && at.slot.is_none()) {
                    fresh.push((plan(at.position), g.width));
                }
            }
            Op::Move {
                node: Ref::Node(id),
                at,
            } => {
                gone.insert(*id);
                let of = on_it(id).and_then(|n| gateway(n.kind().as_str(), n.fields()));
                fresh.extend(of.map(|g| (plan(at.position), g.width)));
            }
            Op::Remove {
                node: Ref::Node(id),
            } => {
                gone.insert(*id);
                removed.insert(*id);
            }
            _ => {}
        }
    }
    if fresh.is_empty() && !lays {
        return;
    }
    let kids = tree.handle(ground).and_then(|h| tree.children(h));
    let kids: Vec<_> = kids.unwrap_or(&[]).iter().collect();
    let there = kids.iter().filter_map(|h| {
        let n = tree.node(**h).filter(|n| !gone.contains(&n.id()))?;
        n.fields().get(&F_DOORWAYS)?;
        let g = gateway(n.kind().as_str(), n.fields())?;
        Some((plan(n.place()?.position), g.width))
    });
    let all: Vec<_> = match lays {
        true => there.chain(fresh.iter().copied()).collect(),
        false => Vec::new(),
    };
    // What the batch lays.
    for op in &mut batch.ops {
        let Op::Place {
            kind,
            parent,
            fields,
            ..
        } = op
        else {
            continue;
        };
        let on_ground = *parent == Ref::Node(ground);
        let Some(b) = border(kind.as_str(), fields).filter(|_| on_ground) else {
            continue;
        };
        for g in &all {
            let Some(line) = fields.get(&F_LINE) else {
                break;
            };
            let said = fields.get(&F_OPENINGS);
            if let Some(more) = sim::borders::opened_for((line, said), *g, reach(&b)) {
                fields.insert(F_OPENINGS, more);
            }
        }
    }
    // What was there: its line and its openings as the batch leaves them.
    let mut sets = Vec::new();
    for h in kids.iter().filter(|_| !fresh.is_empty()) {
        let laid = |n: &NodeRef<'_>| sim::borders::laid(n) && !removed.contains(&n.id());
        let Some(n) = tree.node(**h).filter(laid) else {
            continue;
        };
        let Some(b) = border(n.kind().as_str(), n.fields()) else {
            continue;
        };
        let node = Ref::Node(n.id());
        // Rows the batch itself adds or takes away there: its creator says the openings.
        let says = |op: &Op| {
            matches!(op, Op::Rows { node: r, field: F_OPENINGS, .. }
                | Op::RowsOut { node: r, field: F_OPENINGS, .. } if *r == node)
        };
        if batch.ops.iter().any(says) {
            continue;
        }
        let by_then = |of: u64| {
            let set = batch.ops.iter().rev().find_map(|op| match op {
                Op::Set { node: r, field, to } if *r == node && *field == of => Some(to.clone()),
                _ => None,
            });
            set.or_else(|| n.fields().get(&of).cloned())
        };
        let (Some(line), was) = (by_then(F_LINE), by_then(F_OPENINGS)) else {
            continue;
        };
        let mut said = was.clone();
        for g in &fresh {
            let more = sim::borders::opened_for((&line, said.as_ref()), *g, reach(&b));
            said = more.or(said);
        }
        if let Some(to) = said.filter(|s| Some(s) != was.as_ref()) {
            let field = F_OPENINGS;
            sets.push(Op::Set { node, field, to });
        }
    }
    batch.ops.extend(sets);
}

/// The link of the doorway that a start gives the gate `gate`: derived, so that the map and the log of one start name the
/// same. Its scope is the first 16 bytes of the SHA-256 of a label and the gate's id.
fn link_of(gate: Id) -> Option<Id> {
    let mut input = b"souls:gateway\0".to_vec();
    input.extend_from_slice(&gate.scope().0);
    input.extend_from_slice(&gate.counter().to_be_bytes());
    let mut scope = [0; 16];
    scope.copy_from_slice(&sha256(&input)[..16]);
    Id::new(Scope(scope), 0)
}

/// `tree` with `effects` written.
fn with(tree: &Tree, header: &Header, effects: &[Effect]) -> Result<Tree, String> {
    let mut after = tree.frozen();
    let part = part_of(tree, header, effects.to_vec())?;
    after.apply(header, &part).map_err(|e| e.to_string())?;
    Ok(after)
}

/// The openings a start makes, written at `now`: in each hedge, or other thing that stands up along its line, that has no
/// boxes yet, where a gate stands in it that is a doorway. So such a hedge gets its boxes by this start with the way in
/// that it always had, and nobody has to say one.
fn opened_at_start((tree, now): (&Tree, Micros), entries: &Json) -> Result<Vec<Effect>, Refusal> {
    let ground = crate::buildsafe::ground_in(tree);
    let kids = ground.and_then(|g| tree.children(tree.handle(g)?));
    let kids = kids.unwrap_or(&[]);
    let (gateway, border) = (
        of_kinds(entries, tree, Gateway::read),
        of_kinds(entries, tree, stands),
    );
    let gate = |h: &Handle| {
        let n = tree.node(*h)?;
        n.fields().get(&F_DOORWAYS)?;
        gateway(&n).and_then(|g| Some((plan(n.place()?.position), g.width)))
    };
    let gates: Vec<_> = kids.iter().filter_map(gate).collect();
    if gates.is_empty() {
        return Ok(Vec::new());
    }
    let one = |h: &Handle| {
        let n = tree
            .node(*h)
            .filter(|n| !n.fields().contains_key(&F_SOLIDS))?;
        let (line, b) = (n.fields().get(&F_LINE)?, border(&n)?);
        let mut said = None;
        for g in &gates {
            let was = said.as_ref().or_else(|| n.fields().get(&F_OPENINGS));
            let more = sim::borders::opened_for((line, was), *g, reach(&b));
            said = more.or(said);
        }
        Some(set_by_world(tree, n.id(), vec![(F_OPENINGS, said?)], now))
    };
    kids.iter().filter_map(one).collect()
}

/// What a start gives the gates ([`given`]), with the openings round them, and the world with that. What cannot be looked
/// at never holds up a start: then none gets any. Each line is said in the world's log; a start's maps are cut from the
/// same answer before its clock runs, `now` 0, which says nothing.
pub fn stand_in(
    (tree, header, now): (&Tree, &Header, Micros),
    entries: &Json,
    bodies: Bodies<'_>,
) -> (Vec<Effect>, Option<Tree>) {
    let mut said = Vec::new();
    let done = given((tree, header, now), entries, bodies, &mut said).and_then(|effects| {
        if effects.is_empty() {
            return Ok((effects, None));
        }
        with(tree, header, &effects).map(|after| (effects, Some(after)))
    });
    // And the openings of what stands there without boxes yet, round every gate that is a doorway by now.
    let done = done.and_then(|(mut effects, after)| {
        let by_now = after.as_ref().unwrap_or(tree);
        let more = opened_at_start((by_now, now), entries).map_err(|e| e.to_string())?;
        if more.is_empty() {
            return Ok((effects, after));
        }
        let after = with(by_now, header, &more)?;
        effects.extend(more);
        Ok((effects, Some(after)))
    });
    let done = done.unwrap_or_else(|why| {
        said.push(format!("no gate gets a doorway at this start: {why}"));
        (Vec::new(), None)
    });
    if now != 0 {
        said.iter().for_each(|l| eprintln!("worldd: {l}"));
    }
    done
}

/// What a start gives the gates on the open ground that stood before their kind had the word: each its doorway, written
/// at `now`. One that would leave one of `bodies` in the way or without a way out stays as it was until a start that finds
/// nobody there; `said` gets a line for it, which names the gate and never the Soul.
pub(super) fn given(
    (tree, header, now): (&Tree, &Header, Micros),
    entries: &Json,
    (bodies, sizes): Bodies<'_>,
    said: &mut Vec<String>,
) -> Result<Vec<Effect>, String> {
    let Some(ground) = crate::buildsafe::ground_in(tree) else {
        return Ok(Vec::new());
    };
    let says = of_kinds(entries, tree, Gateway::read);
    let bare = |h: &Handle| {
        let n = tree.node(*h)?;
        let has = |f| n.fields().contains_key(&f);
        if has(F_OPEN_DOOR_LINK) || has(F_DOORWAYS) || has(F_LINE) {
            return None;
        }
        let link = link_of(n.id()).filter(|l| tree.link(*l).is_none())?;
        says(&n).map(|gate| (n.id(), link, gate))
    };
    let kids = tree.handle(ground).and_then(|h| tree.children(h));
    let mut gates: Vec<_> = kids.unwrap_or(&[]).iter().filter_map(bare).collect();
    let one = |(id, link, gate): &(Id, Id, Gateway)| {
        let n = tree.handle(*id).and_then(|h| tree.node(h));
        let n = n.ok_or("a gate that is gone")?;
        let mut of = vec![link.to_value()];
        of.extend(row(n.kind().as_str(), gate));
        let set = |field, to| Change::Set {
            node: *id,
            field,
            to,
            by: None,
        };
        let changes = vec![
            Change::Link {
                link: *link,
                ty: Name::new(DOORWAY).ok_or("a doorway's type")?,
                ends: [*id, ground],
                owner: End::First,
                audience: n.audience(),
            },
            set(F_DOORWAYS, Value::Array(vec![Value::Array(of)])),
            set(F_OPEN_DOOR_LINK, link.to_value()),
        ];
        crate::carrier::entry(tree, *id, changes, now, Cause::World, Actor::World)
            .map_err(|e| e.to_string())
    };
    let mut by_size: BTreeMap<Size, Vec<Who>> = BTreeMap::new();
    for w in bodies {
        let size = sizes.get(&w.body).copied().unwrap_or(Size::Standard);
        by_size.entry(size).or_default().push(w.clone());
    }
    let mut looks = None;
    for _ in 0..LOOKS {
        let effects = gates.iter().map(one).collect::<Result<Vec<_>, _>>()?;
        if effects.is_empty() || by_size.is_empty() {
            return Ok(effects);
        }
        let look = match &mut looks {
            Some(l) => l,
            none => none.insert(Looks::new(
                (tree, header),
                ground,
                by_size.keys().copied().collect(),
            )?),
        };
        let mut stay = Vec::new();
        for (size, guard) in look.at(effects.clone())? {
            for s in guard.judge(by_size.get(&size).map_or(&[][..], |b| b)) {
                let at = stood(tree, ground, &s);
                let far = |id: Id| {
                    let n = tree.handle(id).and_then(|h| tree.node(h));
                    let p = n.and_then(|n| n.place()).map(|p| plan(p.position));
                    p.map_or(i128::MAX, |p| {
                        let [dx, dz] = [p[0] - at[0], p[1] - at[1]].map(i128::from);
                        dx * dx + dz * dz
                    })
                };
                stay.extend(gates.iter().map(|g| g.0).min_by_key(|id| (far(*id), *id)));
            }
        }
        if stay.is_empty() {
            return Ok(effects);
        }
        stay.sort_unstable();
        stay.dedup();
        gates.retain(|(id, ..)| !stay.contains(id));
        said.extend(stay.into_iter().map(|id| {
            format!(
                "{} was placed before its kind was a doorway, and somebody is in it: it lets nobody through, open or not, \
                 until a start that finds nobody there",
                called(tree, id)
            )
        }));
    }
    if !gates.is_empty() {
        said.push(format!(
            "{} more gates let nobody through until the next start",
            gates.len()
        ));
    }
    Ok(Vec::new())
}
