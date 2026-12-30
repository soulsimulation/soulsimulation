//! Room on the ground for a body that goes down on it (#11864). Lying, a body takes a stretch as long as it is tall; the
//! ground it stands on is only as wide as its feet. Three who watched the stars half a metre apart lay down through each
//! other, with their feet in a fire.
//!
//! - **When.** Before a move that is made on the ground (`Move::ground`) starts, before a body lies down where it stands
//!   (`Step::Settle`), and before an act of the body's own that
//!   ends in a posture on the ground is done. Asked once for each: a move that repeats finds its body where it lies.
//! - **What it needs.** The stretch its body takes there ([`Down::along`]), as wide as the body, clear of what stands on
//!   the ground, of doorways and of every other body: one that stands or goes by takes its own round, one that is down, or
//!   on its way to a place to go down, its stretch.
//! - **What it does.** Nothing where that is free, so whoever is alone goes down where it stands. Else it turns, or walks to
//!   the nearest free place close by ([`Reach::free_ground`]), by a walk of its own act. With no such place the act is
//!   refused [`NO_FREE_GROUND`].
//! - A body in a place of a thing (a bench, a mat, a hammock) lies as that place says, and is not asked.
//!
//! No code here names a kind or a move.

use replica::effects::Refusal;
use replica::encode::Value;
use replica::ids::Id;
use replica::moves::Move;
use replica::pose::{Quat, Support, Vec3};
use replica::tree::Tree;
use replica::world_model::show;
use skills::form_runner::{self, Step};

use super::amounts::of_kind;
use super::{FormRun, Forms, World, name};
use crate::controller::{Controller, Stance};
use crate::moves::Reach;

/// The refusal of an act that goes down on the ground where there is no room for it.
pub const NO_FREE_GROUND: &str = "no-free-ground";
/// The point a walk to free ground is named by: no entry has it.
const ASIDE: &str = "souls:aside";
/// How often one step looks for another place: others go down meanwhile.
const TRIES: u8 = 3;

/// How a body is down on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    /// On its back, its middle where it stood.
    Lies,
    /// Face down or on hands and feet, its feet where it stood.
    Prone,
    /// Sitting or kneeling: it takes the round it stands on.
    Sits,
}

impl Down {
    /// The line its body lies along, µm along the way it faces from where it stands, for a body `tall` and of radius
    /// `radius` µm: its ends, each a radius from the body's own.
    pub fn along(self, tall: i64, radius: i64) -> [i64; 2] {
        let half = (tall / 2 - radius).max(0);
        match self {
            Down::Lies => [-half, half],
            Down::Prone => [0, 2 * half],
            Down::Sits => [0, 0],
        }
    }

    /// How `m` is made on the ground, if it is.
    pub(super) fn of(m: &Move) -> Option<Down> {
        m.ground
            .then_some(if m.lying { Down::Lies } else { Down::Prone })
    }

    /// The posture the word of a `posture` field says, where it is one on the ground: `eden:lie` as an act of the body
    /// wrote it, `lie` as a seat did.
    fn posture(word: &Value) -> Option<Down> {
        let Value::Text(word) = word else {
            return None;
        };
        match word.as_str().rsplit(':').next() {
            Some("lie") => Some(Down::Lies),
            Some("sit" | "kneel") => Some(Down::Sits),
            _ => None,
        }
    }
}

/// A body that is down, or goes down: how, the way it faces, and where, a node and the point in its frame, when that is
/// not where it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lain {
    pub body: Id,
    pub down: Down,
    pub faces: Quat,
    pub at: Option<(Id, Vec3)>,
}

/// Where a body may go down ([`Reach::free_ground`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Free {
    /// Where it stands, as it faces.
    Here,
    /// `by` from where it stands, facing `faces` (1 m long), both along the axes of the frame it stands in, µm.
    There { by: Vec3, faces: Vec3 },
    /// Nowhere near: the bodies in the way where it stands, nearest first.
    Nowhere(Vec<Id>),
}

/// The ground a run's step takes: the step, and where its body goes down for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Goes {
    /// The step it goes down in; for a posture its act ends in, the number of steps.
    step: usize,
    lain: Lain,
    tries: u8,
}

/// What a run does before its body goes down.
pub(super) enum Before {
    /// It goes down where it stands.
    Down,
    /// It walks there first.
    Walk(Step),
    Refused(Refusal),
}

/// Tells the others where `body` is down from now on (#11884, [`Controller::goes_down`]): as `down` where it stands, or
/// nowhere.
pub(super) fn takes(controller: &mut Controller, body: Id, down: Option<Down>) {
    let line = down
        .zip(controller.build(body))
        .map(|(down, b)| down.along(b.height_mm * 1000, b.size.radius_mm() * 1000));
    controller.goes_down(body, line);
}

impl Forms {
    /// The posture on the ground that the act of `fr` puts its own body in as it is done.
    pub(super) fn ends_down<G, R>(&self, w: &World<'_, G, R>, fr: &FormRun) -> Option<Down> {
        Down::posture(self.leaves_it(w.tree, fr)?)
    }

    /// The posture that the act of `fr` writes on its own body as it is done.
    pub(super) fn leaves_it<'f>(&self, tree: &Tree, fr: &'f FormRun) -> Option<&'f Value> {
        if fr.node != fr.body || fr.long.is_some() {
            return None;
        }
        let node = tree.node(tree.handle(fr.body)?)?;
        let field = of_kind(&self.postures, node.kind().as_str())?;
        fr.effects.iter().find_map(|e| match e {
            form_runner::Effect::Set { field: f, to } if f == field => Some(to),
            _ => None,
        })
    }

    /// How the body of `fr` is down once its act has ended, `done` or not (#11884): in the posture the act leaves it in,
    /// else in the one it was in.
    pub(super) fn stays_down<G, R>(
        &self,
        w: &World<'_, G, R>,
        fr: &FormRun,
        done: bool,
    ) -> Option<Down> {
        if let Some(word) = self.leaves_it(w.tree, fr).filter(|_| done) {
            return Down::posture(word);
        }
        let node = w.tree.node(w.tree.handle(fr.body)?)?;
        let field = of_kind(&self.postures, node.kind().as_str())?;
        Down::posture(node.fields().get(field)?)
    }

    /// Every other body that is down, or on its way to a place to go down.
    fn lain<G, R>(&self, w: &World<'_, G, R>, body: Id) -> Vec<Lain> {
        let runs = self.runs.values().filter_map(|fr| Some(fr.goes?.lain));
        let mut all: Vec<Lain> = runs.filter(|l| l.body != body).collect();
        for b in w.controller.bodies().chain(w.controller.resting()) {
            if b.id == body || matches!(b.pose.support, Support::Slot) {
                continue;
            }
            let read = || {
                // One that settled in a posture (`Step::Settle`) has it for its stance; its fields say nothing of it.
                if self.settled.contains_key(&b.id) {
                    let lies = w.controller.input(b.id)?.stance == Stance::Lie;
                    return Some(if lies { Down::Lies } else { Down::Sits });
                }
                let node = w.tree.node(w.tree.handle(b.id)?)?;
                let field = of_kind(&self.postures, node.kind().as_str())?;
                Down::posture(node.fields().get(field)?)
            };
            if !all.iter().any(|l| l.body == b.id)
                && let Some(down) = read()
            {
                all.push(Lain {
                    body: b.id,
                    down,
                    faces: b.pose.orientation,
                    at: None,
                });
            }
        }
        all
    }

    /// What run `run` does before its body goes down as `down` in step `step`, and the ground it takes for it.
    pub(super) fn before_down<G, R: Reach>(
        &mut self,
        w: &World<'_, G, R>,
        run: super::RunId,
        (step, down): (usize, Down),
    ) -> Before {
        let Some(fr) = self.runs.get(&run) else {
            return Before::Down;
        };
        let body = fr.body;
        let Some(b) = w.controller.body(body) else {
            return Before::Down;
        };
        if !matches!(b.pose.support, Support::Surface { .. }) {
            return Before::Down;
        }
        // A walk to free ground stands before the step it is for: the step's number is one more after it.
        let before = fr.goes;
        let tries = before.map_or(0, |g| if g.step == step { g.tries } else { 0 });
        let mine = Lain {
            body,
            down,
            // What its walk turned it to last, which it may not face yet.
            faces: fr.turned.unwrap_or(b.pose.orientation),
            at: None,
        };
        let others = self.lain(w, body);
        let (goes, then) = match w.reach.free_ground(&mine, &others, tries > 0) {
            None | Some(Free::Here) => (mine, Before::Down),
            Some(Free::There { by, faces }) if tries < TRIES => {
                let at = b.pose.position;
                let to = Vec3::new(
                    at.x.saturating_add(by.x),
                    at.y.saturating_add(by.y),
                    at.z.saturating_add(by.z),
                );
                let turned = crate::controller::facing_toward(Vec3::ZERO, faces);
                let lain = Lain {
                    faces: turned.unwrap_or(mine.faces),
                    at: Some((b.pose.frame.node, to)),
                    ..mine
                };
                let walk = Step::WalkTo {
                    point: name(ASIDE),
                    at: by,
                    on: Some(body),
                    approach: false,
                    face: Some(form_runner::Facing::Way(faces)),
                };
                (lain, Before::Walk(walk))
            }
            Some(found) => {
                let by = match found {
                    Free::Nowhere(by) => by,
                    _ => Vec::new(),
                };
                return Before::Refused(none_free(&by));
            }
        };
        let walks = matches!(then, Before::Walk(_));
        if let Some(fr) = self.runs.get_mut(&run) {
            fr.goes = Some(Goes {
                step: step + usize::from(walks),
                lain: goes,
                tries: tries + u8::from(walks),
            });
        }
        then
    }

    /// Whether run `run`'s body is down for step `step` already.
    pub(super) fn is_down_for(&self, run: super::RunId, step: usize) -> bool {
        let goes = self.runs.get(&run).and_then(|fr| fr.goes);
        goes.is_some_and(|g| g.step == step && g.lain.at.is_none())
    }
}

fn none_free(by: &[Id]) -> Refusal {
    let who = match by {
        [] => "something stands there".to_owned(),
        by => {
            let all: Vec<String> = by.iter().take(3).map(|b| show(*b)).collect();
            format!("{} in the way", all.join(", "))
        }
    };
    Refusal {
        name: NO_FREE_GROUND,
        detail: format!(
            "a body needs free ground of its own length here, and there is none within a few steps ({who}); next: walk \
             to open ground, then ask again"
        ),
    }
}
