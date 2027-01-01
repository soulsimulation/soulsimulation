//! The never-stuck ladder in a served world (0.133 N1, after 0.132 A2-3): `sim::unstick`'s [`Ladder`] climbed over
//! the bodies' own runner after each tick ([`crate::bodies::Bodies::step`]).
//!
//! - **The walkers.** Each gateway walk the planner places (K18b's answer: its place and legs) is kept by the ladder
//!   for its order, the first time it is placed; a walk that ended is let go.
//! - **The rungs**, as `sim::unstick` declares them, by time without progress: at 3 s routed again from where it
//!   stands; at 5 s each still body in its way with no order to stay is stepped aside by the world (A2-3's rule); at
//!   9 s it passes with a shoulder turn; at 15 s its order ends by name, `goal-unreachable`, naming what it waited for.
//!   The walk's receipt is that refusal by name.
//! - **The last rung.** A body the runner found off the ground after an edit (`Runner::off_ground`, G3) walks out to
//!   the nearest point it may stand on, at walking speed, collision off: never into ground sealed off from the main
//!   ground, never within a body's room of another body or of where one is going (#7145); with none near, it waits
//!   and is asked again a second later. One a restart found inside a thing's boxes ([`Unstuck::found`], #7129) is
//!   never moved for the overlap: it walks out only when its own walk runs.
//! - **Recorded.** Every rung climbed is one entry of the world's own, actor and cause the world, on the walker (on
//!   the body moved for a step aside): an event named for the rung ([`event`]), with the walker and its order, and
//!   what the rung names.
//!
//! A gateway walk is no longer ended by C21's 3 s watch: the ladder decides (`crate::acts`).

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Actor, Body, Cause, Effect, Envelope, Event, Rest};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use replica::world_model::Audience;
use sim::host::{Planned, Runner};
use sim::unstick::{Asked, Asks, Ladder, Record, Rung};
use sim::walk::town::Town;

/// The ladder of a served world, which walks one who sleeps before a way out of it ([`crate::bodies`], #11528).
fn ladder() -> Ladder {
    let mut ladder = Ladder::served();
    ladder.asks_who_lies = true;
    ladder
}

/// The ladder over a served world's walkers. Its records are taken from it as they are written ([`Unstuck::after`]),
/// so it holds a tick's at most, never every rung climbed in the world's life (#2803).
pub struct Unstuck {
    pub ladder: Ladder,
    /// The bodies off the ground a walk-out was asked for (each once while it is off the ground).
    asked_out: BTreeSet<Id>,
    /// The bodies a restart found off the ground over no seat (#7129: inside a thing's boxes): never moved to resolve
    /// the overlap, each is walked out only when its own walk runs, and that walk goes on from where it lands. A body
    /// walked out stays in `Runner::off_ground` until a ground change finds it again (`Runner::reground`), as after an
    /// edit; its held mark is cleared when it lands, so its walks run.
    pub found: BTreeSet<Id>,
    /// The bodies whose walk-out was refused `no-room` (#7145), by when each is asked again.
    again: BTreeMap<Id, Micros>,
}

impl Default for Unstuck {
    fn default() -> Unstuck {
        Unstuck {
            ladder: ladder(),
            asked_out: BTreeSet::new(),
            found: BTreeSet::new(),
            again: BTreeMap::new(),
        }
    }
}

impl Unstuck {
    /// Keeps each walk the planner placed this tick, the first time it is placed for its order.
    pub fn planned(&mut self, runner: &Runner, planned: &Planned) {
        self.ladder.ways_found(&planned.lines);
        for (who, (order, placed)) in &planned.places {
            let Ok((place, legs, _)) = placed else {
                continue;
            };
            if self.ladder.order(*who) == Some(*order) {
                // Placed again for the same order: the ladder's reroute asked for it.
                self.ladder.routed(runner, *who, legs.clone());
                continue;
            }
            if !runner.asks.contains_key(who) {
                continue;
            }
            // The node it stands on there: the target's, or an overflow's round a crowded target (A2-5).
            self.ladder.add(
                *who,
                *order,
                crate::bodies::WALK,
                place.node,
                place.at,
                legs.clone(),
            );
        }
    }

    /// After the runner's tick: the bodies off the ground walk out, the rungs are climbed, the walks that ended are let
    /// go. Returns the world's entries for the rungs climbed since the last call.
    pub fn after(&mut self, runner: &mut Runner, town: &mut Town) -> Vec<Effect> {
        self.asked_out.retain(|b| runner.off_ground.contains(b));
        self.found.retain(|b| runner.off_ground.contains(b));
        self.again.retain(|b, _| runner.off_ground.contains(b));
        let off: Vec<Id> = runner
            .off_ground
            .iter()
            .filter(|b| !self.asked_out.contains(*b))
            .filter(|b| self.again.get(*b).is_none_or(|&t| runner.now >= t))
            .filter(|b| !self.found.contains(*b) || runner.running(**b))
            .copied()
            .collect();
        for b in off {
            self.asked_out.insert(b);
            if self.ladder.order(b).is_none()
                && let Some(me) = runner.controller.body(b)
            {
                let (node, at) = (sim::walk::node_of(me), me.pose.position);
                self.ladder
                    .add(b, b, crate::bodies::WALK, node, at, Vec::new());
            }
            if let Err(r) = self.ladder.walk_out(runner, &*town, b) {
                // No point near clear of the others (#7145): it waits, held, and is asked again a while later.
                if r.name == sim::unstick::NO_ROOM {
                    self.asked_out.remove(&b);
                    self.again.insert(b, runner.now + sim::unstick::OUT_AGAIN);
                    continue;
                }
                eprintln!(
                    "worldd: {} could not walk out: {}",
                    replica::world_model::show(b),
                    r.name
                );
            }
        }
        self.ladder.sent_again(runner);
        self.ladder.after(runner, town);
        self.ladder.forget_ended(runner);
        self.written()
    }

    /// The world's entries for the rungs climbed since the last call, taken from the ladder: its records are not
    /// kept once they are written (#2803; kept, they grew by about half a megabyte a minute at 1,000 agents).
    fn written(&mut self) -> Vec<Effect> {
        self.ladder.log.drain(..).map(|r| entry(&r)).collect()
    }
}

/// The event name of a rung: `souls:` and the rung's own name (`reroute`, `make-way`, `step-aside`, `shoulder-turn`,
/// `order-ended`, `walk-out`, `walked-out`).
pub fn event(rung: &Rung) -> String {
    format!("souls:{}", rung.name())
}

fn point(p: Vec3) -> Value {
    let i =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    Value::Array(vec![i(p.x), i(p.y), i(p.z)])
}

fn read_point(v: &Value) -> Option<Vec3> {
    let i = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    let Value::Array(p) = v else {
        return None;
    };
    let [x, y, z] = p.as_slice() else {
        return None;
    };
    Some(Vec3::new(i(x)?, i(y)?, i(z)?))
}

/// The event by which a checkpoint keeps the asks ([`asks_kept`]).
const ASKS: &str = "souls:asks";

/// How the asks changed from `was` to `now` ([`Ladder::asks`]), as a tick's part keeps it (`answers::ASKS`):
/// `[[[asked, for whom, that one's order, speed µm/s, each point left of its way µm (once it steps)], ...],
/// [[asked, for whom], ...]]`,
/// those new or changed and those over; `None` for no change.
pub fn asks_changed(was: &Asks, now: &Asks) -> Option<Value> {
    let row = |(&(id, who), a): (&(Id, Id), &Asked)| {
        let speed = Value::Uint(u64::try_from(a.speed).unwrap_or(0));
        let mut row = vec![id.to_value(), who.to_value(), a.order.to_value(), speed];
        row.extend(a.way.iter().copied().map(point));
        Value::Array(row)
    };
    let new = now.iter().filter(|(pair, a)| was.get(pair) != Some(a));
    let over = was.keys().filter(|pair| !now.contains_key(pair));
    let new: Vec<Value> = new.map(row).collect();
    let over: Vec<Value> = over
        .map(|(id, who)| Value::Array(vec![id.to_value(), who.to_value()]))
        .collect();
    (!new.is_empty() || !over.is_empty())
        .then(|| Value::Array(vec![Value::Array(new), Value::Array(over)]))
}

/// `asks` with a change [`asks_changed`] wrote; a row this build does not read is passed over, and nobody steps for it.
pub fn asks_read(asks: &mut Asks, change: &Value) {
    let rows = |v: Option<&Value>| match v {
        Some(Value::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    let Value::Array(both) = change else {
        return;
    };
    let id = |v: Option<&Value>| replica::effects::read_id(v?).ok();
    for row in rows(both.first()) {
        let row = rows(Some(&row));
        let (Some(asked), Some(who), Some(order), Some(Value::Uint(speed))) =
            (id(row.first()), id(row.get(1)), id(row.get(2)), row.get(3))
        else {
            continue;
        };
        let speed = i64::try_from(*speed).unwrap_or(0);
        let Some(way) = row.iter().skip(4).map(read_point).collect() else {
            continue;
        };
        asks.insert((asked, who), Asked { order, speed, way });
    }
    for row in rows(both.get(1)) {
        let row = rows(Some(&row));
        if let (Some(asked), Some(who)) = (id(row.first()), id(row.get(1))) {
            asks.remove(&(asked, who));
        }
    }
}

/// The asks as a checkpoint carries them, among its records of the wind-down: an entry of the world's own, which a build
/// before this one passes over. `None` for none.
pub fn asks_kept(asks: &Asks, at: Micros) -> Option<Effect> {
    let rows = asks_changed(&Asks::new(), asks)?;
    let &(node, _) = asks.keys().next()?;
    Some(Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![Event {
            name: Name::new(ASKS).unwrap_or_else(|| unreachable!("a name")),
            fields: BTreeMap::from([(1, rows)]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    })
}

/// The asks among a checkpoint's records `carried` ([`asks_kept`]).
pub fn asks_carried(carried: &[Effect]) -> Asks {
    let mut asks = Asks::new();
    let events = carried.iter().flat_map(|e| e.events.iter().flatten());
    for rows in events
        .filter(|v| v.name.as_str() == ASKS)
        .filter_map(|v| v.fields.get(&1))
    {
        asks_read(&mut asks, rows);
    }
    asks
}

fn text(t: &str) -> Value {
    Value::Bytes(t.as_bytes().to_vec())
}

/// The world's entry for one record: on the walker (on the body moved, for a step aside), its event's fields 1 the
/// walker and 2 its order, then the rung's own: make-way 3 the still body; step-aside 3 the body, 4 from, 5 to;
/// order-ended 3 the name, 4 what it waited for; walk-out 3 its node, 4 from, 5 to; walked-out 3 where it stands.
pub fn entry(r: &Record) -> Effect {
    let mut fields = BTreeMap::from([(1, r.who.to_value()), (2, r.order.to_value())]);
    let mut node = r.who;
    match &r.rung {
        Rung::MakeWay { to } => {
            fields.insert(3, to.to_value());
        }
        Rung::StepAside { body, from, to, .. } => {
            node = *body;
            fields.extend([(3, body.to_value()), (4, point(*from)), (5, point(*to))]);
        }
        Rung::Ended { name, detail } => {
            fields.extend([(3, text(name)), (4, text(detail))]);
        }
        Rung::WalkOut { node: n, from, to } => {
            fields.extend([(3, n.to_value()), (4, point(*from)), (5, point(*to))]);
        }
        Rung::WalkedOut { at } => {
            fields.insert(3, point(*at));
        }
        Rung::Reroute | Rung::Shoulder => {}
    }
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: r.at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![Event {
            name: Name::new(&event(&r.rung))
                .unwrap_or_else(|| unreachable!("a rung's name is a name")),
            fields,
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

/// #8853: the world's entry for a body standing still in the way of a sit that waits for it: the event a stalled walk
/// writes for a still body (`souls:make-way`), on the one who waits: 1 the one who waits, 2 its intent, 3 the still
/// body, 4 the thing whose place is waited for, 5 when the wait ends at the latest, world time µs, and (#8941) 6 the
/// place the waiter's line runs to, as a refusal's place to stand is written (`replica::intents::Stand`, without `again`):
/// `{1: the floor, 2: [x, y, z] µm in its frame}`, so the body in the way steps off that line, not off a line to the
/// thing's middle. 4 is written only when `thing` (the caller's hiding rule lets anyone read it: [`thing_shown`]), and
/// 6 only when `place` ([`place_shown`]) and it is known.
pub fn in_way(w: &sim::forms::InWay, thing: bool, place: bool) -> Effect {
    let mut e = entry(&Record {
        at: w.at,
        who: w.waiter,
        order: w.intent,
        rung: Rung::MakeWay { to: w.by },
    });
    if let Some(ev) = e.events.as_mut().and_then(|v| v.first_mut()) {
        if thing {
            ev.fields.insert(4, w.thing.to_value());
        }
        ev.fields
            .insert(5, Value::Uint(u64::try_from(w.until).unwrap_or(0)));
        if let Some((on, p)) = w.to.filter(|_| place) {
            let stand = replica::intents::Stand {
                on,
                at: [p.x, p.y, p.z],
                again: false,
                carried: false,
            };
            ev.fields.insert(6, stand.to_value());
        }
    }
    e
}

/// #11082: somebody asked aside from where a joined build needs the ground: the event a stalled walk writes for a still
/// body (`souls:make-way`), on the member who waits: 1 the member, 2 its join, 3 the body asked, 5 until when it is left to
/// go by itself, world time µs, 6 the place that is needed, 7 where it may step to, when there is such a place a step or two
/// away (6 and 7 as [`in_way`] writes a place), and 8 the build, which it tells that it stays (`activity:decline`). 9 is 1
/// where it is asked the second time, being at something still: to finish that, or to let go of what it holds.
pub struct AsksAside {
    pub at: Micros,
    pub waiter: (Id, Id),
    pub by: Id,
    pub until: Micros,
    pub place: (Id, Vec3),
    pub step_to: Option<(Id, Vec3)>,
    pub build: Id,
    pub again: bool,
}

impl AsksAside {
    pub fn entry(&self) -> Effect {
        let (who, order) = self.waiter;
        let mut e = entry(&Record {
            at: self.at,
            who,
            order,
            rung: Rung::MakeWay { to: self.by },
        });
        let stand = |(on, p): (Id, Vec3)| {
            let at = [p.x, p.y, p.z];
            replica::intents::Stand {
                on,
                at,
                again: false,
                carried: false,
            }
            .to_value()
        };
        if let Some(ev) = e.events.as_mut().and_then(|v| v.first_mut()) {
            let until = Value::Uint(u64::try_from(self.until).unwrap_or(0));
            ev.fields.extend([
                (5, until),
                (6, stand(self.place)),
                (8, self.build.to_value()),
            ]);
            ev.fields.extend(self.step_to.map(|p| (7, stand(p))));
            ev.fields.extend(self.again.then_some((9, Value::Uint(1))));
        }
        e
    }
}

/// #11082: the entry for one whom build `build` asked aside and who answers, under intent `by.0` of Soul `by.1`, that it
/// stays: `souls:stays` at its body, 1 the body, 2 the build.
pub fn stays(at: Micros, by: (Id, Id), (body, build): (Id, Id)) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::Intent(by.0),
            actor: Actor::Soul(by.1),
            audience: Audience::Everyone,
            node: body,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![Event {
            name: Name::new("souls:stays").unwrap_or_else(|| unreachable!("a name")),
            fields: BTreeMap::from([(1, body.to_value()), (2, build.to_value())]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

/// #11082: the world's entry for one who was asked aside and is led there: a step aside for `walker` under its join, as
/// [`entry`] writes it, with 6 why, in one sentence.
pub fn led_aside(
    at: Micros,
    (who, order): (Id, Id),
    (body, node): (Id, Id),
    (from, to): (Vec3, Vec3),
    why: &str,
) -> Effect {
    let mut e = entry(&Record {
        at,
        who,
        order,
        rung: Rung::StepAside {
            body,
            node,
            from,
            to,
        },
    });
    if let Some(ev) = e.events.as_mut().and_then(|v| v.first_mut()) {
        ev.fields.insert(6, text(why));
    }
    e
}

/// #8853: what the one who waits is told in its receipt: the thing, who stands in its way (`None`: one it may not
/// see, or who may not see it, so "somebody", no id), and the bound.
pub fn way_waits(thing: Id, by: Option<Id>) -> String {
    format!(
        "{}: {} stands in the way{}; your sit waits, at most {} s, and starts by itself once the way is clear",
        replica::world_model::show(thing),
        by.map_or_else(|| "somebody".to_owned(), replica::world_model::show),
        if by.is_some() { " and is told so" } else { "" },
        sim::forms::WAY_WAIT / 1_000_000
    )
}

/// #8941: whether a waiting sit's make-way (and a queue head's, #8995) may name its thing (field 4), which is public
/// and logged: what goes to everyone names only what everyone may see (#3915). Not when the thing is a closed container or
/// in one ([`crate::closed::Closed::holds`]), nor when it is not shown to everyone, as for field 6 ([`place_shown`]).
pub(crate) fn thing_shown(
    closed: &crate::closed::Closed,
    tree: &replica::tree::Tree,
    thing: Id,
) -> bool {
    !closed.holds(tree, thing) && crate::closed::shown_to_all(tree, thing)
}

/// #8941: whether a waiting sit's make-way (and a queue head's, #8995) may carry the place its line runs to (field 6),
/// which is public and logged: it is known, and its floor and the thing may both be named ([`thing_shown`]: a floor that
/// is itself a closed container may not, nor a thing whose own places are inside it, which a sit from an open floor
/// reaches).
pub(crate) fn place_shown(
    closed: &crate::closed::Closed,
    tree: &replica::tree::Tree,
    thing: Id,
    to: Option<(Id, Vec3)>,
) -> bool {
    to.is_some_and(|(floor, _)| [floor, thing].iter().all(|n| thing_shown(closed, tree, *n)))
}

/// #8941: `words` with the body `by` they name said as "somebody": for one kept from the reader by the closed kinds'
/// rule, as the wait's own words say it ([`way_waits`]). Only the whole id is replaced: `2b:12` in `2b:123`, or in a
/// longer word, is another id, and stays.
pub fn unnamed(words: &str, by: Id) -> String {
    said_as(words, by, "somebody")
}

/// `words` with `called` wherever they name `by`, by its short id or as `Soul` and that.
pub fn said_as(words: &str, by: Id, called: &str) -> String {
    let name = replica::world_model::show(by);
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    let mut out = String::with_capacity(words.len());
    let mut from = 0;
    for (k, _) in words.match_indices(&name) {
        let end = k + name.len();
        if word(words[..k].chars().next_back()) || word(words[end..].chars().next()) {
            continue;
        }
        let before = &words[from..k];
        out.push_str(before.strip_suffix("Soul ").unwrap_or(before));
        out.push_str(called);
        from = end;
    }
    out.push_str(&words[from..]);
    out
}

/// The world's entry for a still body stepped aside at `at` for walker `walker` (a form's walk, whose order the ladder
/// does not keep): the same entry as the ladder's step aside, with the walker as its own order.
pub fn stepped_aside(at: Micros, walker: Id, body: Id, node: Id, from: Vec3, to: Vec3) -> Effect {
    entry(&Record {
        at,
        who: walker,
        order: walker,
        rung: Rung::StepAside {
            body,
            node,
            from,
            to,
        },
    })
}

/// The event name of what a restart did with a body ([`restarted`]).
pub const RESTARTED: &str = "souls:restarted";

/// The world's entry for what a restart did with a body the log had where it may not stand, or that it could not place
/// again where the log had it (`crate::bodies::Bodies::add_body_at_built`): on the body, at `at`, changing nothing, so
/// its Soul's client reads it as it reads the ladder's entries on its body. Its event's fields: 1 the body, 2 how, by
/// name (`climb-out`, `resume-nearest`, `resume-seated`, `resume-seated-other`, `resume-placed`, `resume-stood`,
/// `resume-lifted`, `resume-entry`, `resume-overlap`: found inside a thing's boxes and left there, #7129;
/// `resume-let-out`, `resume-boxed-in`: handed back into a place it cannot rise from, let out or held there, #8470;
/// `resume-holds`: found on a line of holds, carried down them, #7373; `holds-foot-taken`, `holds-foot-blocked`: held
/// on the line while its foot is taken or blocked, #7478), 3 the node it is on now, 4 where the log had it,
/// 5 where it is placed (carried on: where it lands), and with `holds` 6 the line it comes down and each limb's contact
/// on the way (`replica::moves::HoldLine`, as a move record's field 11), so the page draws it on the holds; with `why`
/// 7 why it is left so, in words its client can show (`resume-boxed-in`: held in a place it cannot rise from, #8470).
#[allow(clippy::too_many_arguments)]
pub fn restarted(
    at: Micros,
    body: Id,
    how: &str,
    node: Id,
    from: Vec3,
    to: Vec3,
    holds: Option<&replica::moves::HoldLine>,
    why: Option<&str>,
) -> Effect {
    let mut fields = BTreeMap::from([
        (1, body.to_value()),
        (2, text(how)),
        (3, node.to_value()),
        (4, point(from)),
        (5, point(to)),
    ]);
    if let Some(h) = holds {
        fields.insert(6, h.to_value());
    }
    if let Some(w) = why {
        fields.insert(7, text(w));
    }
    Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: body,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![Event {
            name: Name::new(RESTARTED).unwrap_or_else(|| unreachable!("a name")),
            fields,
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #8941: the words a body is kept out of name it as "somebody" by its whole id only: body `2b:12` is unnamed, and
    /// thing `2b:123`, which starts with it, keeps its own name, wherever either stands in the words.
    #[test]
    fn i8941_unnamed_replaces_the_whole_id_only() {
        let at = |n: u64| Id::new(replica::ids::Scope([0x2b; 16]), n).unwrap();
        let body = at(12);
        assert_eq!(replica::world_model::show(body), "2b:12");
        assert_eq!(
            unnamed("2b:123: 2b:12 stands in the way of 2b:123", body),
            "2b:123: somebody stands in the way of 2b:123"
        );
        assert_eq!(
            unnamed("2b:12: 2b:1234 and 2b:12", body),
            "somebody: 2b:1234 and somebody"
        );
        assert_eq!(unnamed("a2b:12 x2b:12y", body), "a2b:12 x2b:12y");
        assert_eq!(unnamed("nothing of it", body), "nothing of it");
    }

    /// #8941: a waiting sit's `souls:make-way` carries the place its line runs to as field 6 (a place to stand's value,
    /// no `again`), and is the entry of before, fields 1 to 5 only, when the place is not known or may not be told.
    #[test]
    fn i8941_a_make_way_names_the_place_its_line_runs_to_unless_it_may_not() {
        let id = |n| Id::new(replica::ids::Scope([0x2b; 16]), n).expect("an id");
        let w = sim::forms::InWay {
            waiter: id(1),
            intent: id(2),
            by: id(3),
            thing: id(4),
            until: 70_000_000,
            first: true,
            tell: true,
            at: 10_000_000,
            to: Some((id(5), Vec3::new(-350_000, 465_000, 600_000))),
        };
        let fields = |e: &Effect| e.events.as_ref().expect("an event")[0].fields.clone();
        let told = fields(&in_way(&w, true, true));
        assert_eq!(
            told.get(&6).and_then(replica::intents::Stand::from_value),
            Some(replica::intents::Stand {
                on: id(5),
                at: [-350_000, 465_000, 600_000],
                again: false,
                carried: false
            })
        );
        let bare: Vec<u64> = (1..=5).collect();
        for e in [
            in_way(&w, true, false),
            in_way(
                &sim::forms::InWay {
                    to: None,
                    ..w.clone()
                },
                true,
                true,
            ),
        ] {
            let f = fields(&e);
            assert_eq!(
                f.keys().copied().collect::<Vec<_>>(),
                bare,
                "fields 1 to 5 only: {f:?}"
            );
            assert_eq!(f.get(&3), told.get(&3));
        }
    }

    /// #2803: each rung climbed is written once, and the ladder keeps none of them afterwards, however long the
    /// world runs.
    #[test]
    fn the_ladders_records_are_written_once_and_not_kept() {
        let id = |n| Id::new(replica::ids::Scope([0x2b; 16]), n).expect("an id");
        let mut u = Unstuck::default();
        let mut all = Vec::new();
        for tick in 0..1000i64 {
            for k in 0..3 {
                u.ladder.log.push(Record {
                    at: tick,
                    who: id(1 + k),
                    order: id(100 + tick as u64),
                    rung: if k == 0 {
                        Rung::Reroute
                    } else {
                        Rung::MakeWay { to: id(50) }
                    },
                });
            }
            let wrote = u.written();
            assert_eq!(wrote.len(), 3, "a tick's rungs are written with it");
            assert!(u.ladder.log.is_empty(), "none is kept once written");
            all.extend(wrote);
        }
        assert!(u.written().is_empty(), "nothing is written twice");
        let names: Vec<String> = all
            .iter()
            .take(3)
            .map(|e| {
                e.events.as_ref().expect("an event")[0]
                    .name
                    .as_str()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            names,
            ["souls:reroute", "souls:make-way", "souls:make-way"],
            "in the order climbed"
        );
        assert_eq!(all.len(), 3000);
    }
}
