//! The climb a body on a ladder link is published with (#5563): a move record (`souls:climb`) with its line of holds
//! and each limb's contacts ([`sim::links::climb`]), as a climb into a place has. Written the tick the body steps onto
//! the ladder, for the whole way, since the world carries it at one speed. Written again only when that turns out
//! otherwise: it is held up (its hands and feet stay on the rungs they are on), it goes on, a hand of its fills or
//! empties (a hand with a thing in it holds no rung, #9282), or it leaves the ladder before it lands (a record with the
//! same start, cut short, every limb let go).

use std::collections::{BTreeMap, BTreeSet};

use replica::bodies::Class;
use replica::encode::Name;
use replica::ids::Id;
use replica::moves::MoveRecord;
use replica::pose::Vec3;
use replica::time::Micros;
use sim::host::Runner;
use sim::links::Kind;
use sim::links::climb::cut;
use sim::slots::STANDARD_BUILD;
use sim::slots::holds::HandReach;
use sim::walk::town::Town;

/// How many ticks' way a body may be off where its record has it before it is written again.
const OFF: i64 = 2;

/// The contact point a climb's record names: the ladder's rungs.
const RUNGS: &str = "rungs";

/// One body's climb as last written.
struct Written {
    record: MoveRecord,
    /// Where on the ladder's line it was then, µm, and its speed: none while it is held up.
    from: i64,
    speed: Option<i64>,
    /// Where it was last.
    at: Vec3,
    /// The hands it climbs with.
    hands: Vec<Name>,
}

/// Each body on a ladder link, with its climb as last written.
#[derive(Default)]
pub struct Climbs(BTreeMap<Id, Written>);

impl Climbs {
    /// The records to write after a tick, in body order.
    pub fn after(&mut self, runner: &Runner, town: &Town) -> Vec<MoveRecord> {
        let (c, now) = (&runner.controller, runner.now);
        let mut out = Vec::new();
        let on: BTreeSet<Id> = c.crossers().map(|m| m.id).collect();
        self.0.retain(|body, w| {
            let still_on = on.contains(body)
                && c.carrying(*body) == Some(w.record.target)
                && town.climb_of(*body).is_some();
            if !still_on
                && (w.speed.is_none() || now + runner.tick < w.record.contact_at())
                && let Some(holds) = &w.record.holds
            {
                let holds = Some(cut(holds, now));
                let ends = vec![now];
                out.push(MoveRecord {
                    holds,
                    ends,
                    ..w.record.clone()
                });
            }
            still_on
        });
        for body in on {
            let (Some(link), Some(climb)) = (c.carrying(body), town.climb_of(body)) else {
                continue;
            };
            let (Some(m), Some(speed)) = (c.body(body), c.track_speed(body)) else {
                continue;
            };
            let at = m.pose.position;
            let here = climb.along(at);
            let hands = c.climbing_hands(body);
            let speed = match self.0.get_mut(&body) {
                None => Some(speed),
                Some(w) => {
                    let moved = std::mem::replace(&mut w.at, at) != at;
                    let way = |us: Micros| i128::from(speed) * i128::from(us) / 1_000_000;
                    let off = || i128::from(here - w.from) - way(now - w.record.start);
                    let same = w.hands == hands;
                    match w.speed {
                        // Held up short of its landing.
                        Some(_) if !moved && now < w.record.contact_at() => None,
                        // Where the record has it.
                        Some(_) if same && (!moved || off().abs() <= way(OFF * runner.tick)) => {
                            continue;
                        }
                        None if !moved && same => continue,
                        None if !moved => None,
                        _ => Some(speed),
                    }
                }
            };
            let reach = HandReach::of(c.build(body).unwrap_or(STANDARD_BUILD));
            let legs = c.limbs(body, Class::Locomotion);
            let holds = climb.contacts(m.pose.frame.node, at, speed, reach, &legs, &hands, now);
            let (Some(holds), Some(name), Some(contact)) =
                (holds, Name::new(Kind::Ladder.move_name()), Name::new(RUNGS))
            else {
                continue;
            };
            let lands = speed.map_or(now, |v| climb.lands(at, now, v));
            let record = MoveRecord {
                body,
                name,
                revision: 1,
                limbs: legs.into_iter().chain(hands.iter().cloned()).collect(),
                target: link,
                contact,
                start: now,
                ends: vec![lands],
                ended: None,
                land: None,
                holds: Some(holds),
                touch: None,
            };
            out.push(record.clone());
            let w = Written {
                record,
                from: here,
                speed,
                at,
                hands,
            };
            self.0.insert(body, w);
        }
        out
    }
}
