//! A standing follow normally sees the leader's last step. On a shared
//! load that can put the whole first stride on one carrier. Keep the
//! follower's own order until this tick's walk input is known.
use super::{Runner, Staged, Town, hand_on};
use crate::controller::{Controller, Driver, Joint};
use crate::orders::Orders;
use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{ControllerInput, Vec3};
use replica::time::Micros;
use std::collections::BTreeSet;

struct Pair {
    crew: Id,
    follower: Id,
    leader: Id,
    order: Id,
    walk: Id,
    following: Driver,
    walking: Driver,
    offset: [i64; 2],
    input: ControllerInput,
}

fn at_place(me: Vec3, them: Vec3, offset: [i64; 2]) -> bool {
    let r = i128::from(skills::close::THERE);
    let x = i128::from(me.x) - i128::from(them.x) - i128::from(offset[0]);
    let z = i128::from(me.z) - i128::from(them.z) - i128::from(offset[1]);
    x.abs() <= r && z.abs() <= r && x * x + z * z <= r * r
}

pub(super) fn same_frame(c: &Controller, body: Id, leader: Id) -> bool {
    let (Some(a), Some(b)) = (c.body(body), c.body(leader)) else {
        return false;
    };
    a.pose.frame == b.pose.frame
        && a.pose.frame.slot.is_none()
        && !c.carried(body)
        && !c.carried(leader)
}

impl Pair {
    fn near(&self, c: &Controller) -> bool {
        let (Some(a), Some(b)) = (c.body(self.follower), c.body(self.leader)) else {
            return false;
        };
        same_frame(c, self.follower, self.leader)
            && at_place(a.pose.position, b.pose.position, self.offset)
    }

    fn pace(
        &self,
        runner: &Runner,
        joint: &dyn Joint,
        walks: &Staged,
        refused: &[(Id, Refusal)],
    ) -> Option<Vec3> {
        let leader = self.leader;
        if joint.carry_walk(self.follower, self.order, self.offset)
            != Some((self.crew, leader, self.walk))
            || runner.asks.get(&leader)?.1 != self.walk
            || !self.near(&runner.controller)
            || !runner.controller.steers(leader, self.walking)
            || refused.iter().any(|(id, _)| *id == leader)
            || walks.crossings.iter().any(|v| v.0 == leader)
            || walks.ended.iter().any(|v| v.0 == leader)
        {
            return None;
        }
        let n = walks.controls.binary_search_by_key(&leader, |v| v.0).ok()?;
        let (_, driver, control) = walks.controls[n];
        let v = control.velocity;
        let cap = i128::from(skills::close::FAST);
        (driver == self.walking
            && runner.controller.input(leader)?.velocity == v
            && v.y == 0
            && i128::from(v.x).abs() <= cap
            && i128::from(v.z).abs() <= cap
            && i128::from(v.x).pow(2) + i128::from(v.z).pow(2) <= cap * cap)
            .then_some(v)
    }
}

/// Only this tick's standing followers whose inputs depend on their
/// leader. The ordinary batch finishes before takes as usual.
#[must_use]
pub struct Followers {
    now: Micros,
    pairs: Vec<Pair>,
}

impl Followers {
    pub(super) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Remove each eligible input from the batch before either guard sees
    /// it. Expiry, end reasons and cancellation still belong to Orders.
    pub fn take(
        r: &Runner,
        orders: &Orders,
        joint: &dyn Joint,
        now: Micros,
        staged: &mut Staged,
        moving: impl Fn(Id) -> Option<Id>,
    ) -> Self {
        let mut pairs = Vec::new();
        if std::env::var_os("GUARD_ALONE").is_some(){return Self {now,pairs};}
        staged.controls.retain(|&(follower, following, input)| {
            let Some((order, leader, offset)) = orders.fixed_place(follower, following, now) else {
                return true;
            };
            let Some((crew, front, walk)) = joint.carry_walk(follower, order, offset) else {
                return true;
            };
            if leader != front
                || follower == leader
                || moving(leader) != Some(walk)
                || moving(follower).is_some()
            {
                return true;
            }
            let Some(run) = r.runs.iter().find(|v| v.body == leader) else {
                return true;
            };
            let p = Pair {
                crew,
                follower,
                leader,
                order,
                walk,
                following,
                walking: run.driver,
                offset,
                input,
            };
            if !p.near(&r.controller) {
                return true;
            }
            pairs.push(p);
            false
        });
        Self { now, pairs }
    }

    pub(crate) fn apply(
        self,
        r: &mut Runner,
        town: &mut Town,
        orders: &mut Orders,
        joint: &dyn Joint,
        walks: &Staged,
        refused: &[(Id, Refusal)],
    ) {
        if self.now != r.now {
            return;
        }
        // beside::step sorts by body before splitting and merges its
        // chunks in order. Verify strict order once before any lookup.
        let unique = walks.controls.windows(2).all(|w| w[0].0 < w[1].0);
        let mut staged = Staged::default();
        let mut followers = BTreeSet::new();
        for pair in self.pairs {
            let (id, driver) = (pair.follower, pair.following);
            // A take or cancellation can have removed the owner. No stale
            // control (including the original follow) can be handed on.
            if !r.controller.steers(id, driver)
                || orders.fixed_place(id, driver, self.now)
                    != Some((pair.order, pair.leader, pair.offset))
            {
                continue;
            }
            let mut input = pair.input;
            if unique && let Some(v) = pair.pace(r, joint, walks, refused) {
                eprintln!("DEPTH PAIRED {} {} {} {} {} {} {} {} {}",self.now/50000,pair.follower.counter(),pair.leader.counter(),pair.order.counter(),pair.walk.counter(),pair.offset[0],pair.offset[1],v.x,v.z);
                input.velocity = v;
            }
            followers.insert(id);
            staged.controls.push((id, driver, input));
        }
        // Like an ordinary standing follow, a town refusal hands on a
        // stop. It is never a reason to end a separate walk.
        for (_, refusal) in r.guard_order_inputs(town, &followers, &mut staged) {
            eprintln!("standing follow input refused: {refusal}");
        }
        let failed = hand_on(&staged, &mut r.controller);
        staged
            .controls
            .retain(|v| !failed.iter().any(|(id, _)| *id == v.0));
        orders.log_inputs(&staged, self.now);
    }
}
