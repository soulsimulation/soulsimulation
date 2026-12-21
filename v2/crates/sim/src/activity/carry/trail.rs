//! #6034: where a crew really is while it walks: its back carrier follows its place and is always a little off it.

use std::collections::BTreeMap;

use replica::effects::{Change, Event, Refusal};
use replica::encode::Name;
use replica::host::{Answer, Ask, Host, Seen, Skill};
use replica::ids::{Id, Scope};
use replica::pose::{ControllerInput, Vec3};
use skills::close::{Follow, TICK};

use super::turn::Ends;
use super::{len, scale};
use crate::ground::scene::Xz;

/// How many ticks after its leader sets off the back carrier's follow of it begins (measured on a served world, #6034).
const SETS_OFF: usize = 2;

/// Where the crew really is on one walk ([`super::room::led`]), a tick at a time: its front at `pace`, its back by the follow that keeps it in
/// its place ([`Follow::turning`], the very skill), which begins [`SETS_OFF`] ticks later and never quite makes that up.
/// So the back is off its place, the further the longer the crew is and the sharper it turns.
pub fn trailing(from: Ends, to: Ends, pace: i64) -> Vec<Ends> {
    let h = |e: Ends| [e.1[0] - e.0[0], e.1[1] - e.0[1]];
    let step = pace * TICK / 1_000_000;
    let far = len([to.0[0] - from.0[0], to.0[1] - from.0[1]]);
    let (Some(front), Some(back)) = (Id::new(Scope([0; 16]), 0), Id::new(Scope([0; 16]), 1)) else {
        return Vec::new();
    };
    if step <= 0 || far == 0 {
        return Vec::new();
    }
    let mut crew = Crew {
        ids: [front, back],
        at: from,
        now: 0,
        goes: [0, 0],
    };
    let mut keeps = Follow::turning(front, h(from), to.0, h(to), None);
    let mut out = Vec::new();
    // Its back has caught up well within a second of its front's arrival.
    for k in 0..=(far / step) as usize + 20 {
        if k >= SETS_OFF {
            let _ = keeps.step(&mut crew);
        }
        let left = len([to.0[0] - crew.at.0[0], to.0[1] - crew.at.0[1]]);
        let d = [to.0[0] - crew.at.0[0], to.0[1] - crew.at.0[1]];
        let d = scale(d, step.min(left), left.max(1));
        for (p, v) in [(&mut crew.at.0, d), (&mut crew.at.1, crew.goes)] {
            *p = [p[0] + v[0], p[1] + v[1]];
        }
        crew.now += TICK;
        out.push(crew.at);
    }
    out
}

/// What a follow reads of the two ends of a crew, and where it goes this tick, µm.
struct Crew {
    ids: [Id; 2],
    at: Ends,
    now: i64,
    goes: Xz,
}

impl Host for Crew {
    fn now(&self) -> i64 {
        self.now
    }
    fn body(&self) -> Id {
        self.ids[1]
    }
    fn read(&self, node: Id) -> Option<Seen> {
        let at = match self.ids.iter().position(|i| *i == node)? {
            0 => self.at.0,
            _ => self.at.1,
        };
        Some(Seen {
            id: node,
            kind: Name::new("souls:body")?,
            parent: None,
            position: Vec3::new(at[0], 0, at[1]),
            fields: BTreeMap::new(),
        })
    }
    fn control(&mut self, input: ControllerInput) {
        let v = input.velocity;
        self.goes = [v.x, v.z].map(|v| v * TICK / 1_000_000);
    }
    fn ask(&self, _: &Ask) -> Option<Answer> {
        None
    }
    fn set_timer(&mut self, _: i64, _: Name) -> Id {
        self.ids[1]
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        0
    }
    fn cross(&mut self, _: Id, _: i64) {}
    fn emit(&mut self, _: Vec<Change>, _: Option<Event>) -> Result<(), Refusal> {
        Ok(())
    }
}
