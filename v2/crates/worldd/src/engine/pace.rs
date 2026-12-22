//! #9422. Only a pair already holding its load under the same carry
//! can take a step together. Also check their actual relative motion
//! after a walk stops, while a standing order can still try to catch up.
use super::*;
use replica::encode::Value;
use replica::kinds::solid;
use replica::pose::Quat;
use sim::activity::carry::clear::{Stands, keeps_clear};
use sim::mover::Body;

/// A geometric condition of the current walk, never movement authority.
/// The crew owns the leg and the leg already names its front and walk.
/// Preserve which end each carrier held, including when the back leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FixedPair {
    board: Id,
    ends: [Id; 2],
    back_leads: bool,
}

impl Led {
    pub(super) fn covers(&self, board: Id, ends: [Id; 2]) -> bool {
        self.fixed
            == Some(FixedPair {
                board,
                ends,
                back_leads: self.front == ends[1],
            })
            && self.out_from == self.out
            && ends.contains(&self.front)
    }
}

pub(super) fn fixed_pair(
    e: &Engine,
    crew: Id,
    lead: Id,
    turn: Option<[i64; 2]>,
    start: i64,
    end: i64,
) -> Option<FixedPair> {
    if start != end {
        return None;
    }
    let carry = e.carries.get(&crew)?;
    let [first, last] = e.activities.members(crew)? else {
        return None;
    };
    let ends = [first.body, last.body];
    let leader = ends.iter().position(|&body| body == lead)?;
    let other = 1 - leader;
    let a = crew_place(carry, leader, lead, start)?;
    let b = crew_place(carry, other, ends[other], end)?;
    let place = [b[0].checked_sub(a[0])?, b[1].checked_sub(a[1])?];
    let (f, b) = carry.ends().ok()??;
    let heading = [f[0].checked_sub(b[0])?, f[1].checked_sub(b[1])?];
    if heading == [0, 0] || turn.is_some_and(|to| on_plan(place, to) != on_plan(place, heading)) {
        return None;
    }
    Some(FixedPair {
        board: carry.board,
        back_leads: leader == 1,
        ends,
    })
}

// Do not use a step across frames to establish a fixed pair.
pub(super) fn same_space(
    ground: Id,
    ends: [Id; 2],
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
) -> bool {
    ends.into_iter().all(|body| {
        path(body).is_some_and(|p| {
            p.iter()
                .all(|b| b.pose.frame.node == ground && b.pose.frame.slot.is_none())
        })
    })
}

impl CarryJoint<'_> {
    pub(super) fn pair_for(&self, body: Id, order: Id, offset: [i64; 2]) -> Option<(Id, Id, Id)> {
        let e = &self.e;
        let crew = e.activities.holder(body)?;
        let f = self.follows?.get(&(crew, body))?;
        let led = f.led;
        if !f.keeps_offset(
            order,
            *e.led.get(&crew)?,
            e.carries.get(&crew)?.board,
            offset,
        ) || led.front == body
            || e.activities.holder(led.front) != Some(crew)
            || e.kept.contains_key(&crew)
        {
            return None;
        }
        let [x, y] = e.activities.members(crew)? else {
            return None;
        };
        let ends = [x.body, y.body];
        if !led.covers(e.carries.get(&crew)?.board, ends)
            || !ends.contains(&body)
            || !ends.contains(&led.front)
        {
            return None;
        }
        held_pair(2, self.live, e.carries.get(&crew)?, ends)?;
        Some((crew, led.front, led.walk))
    }
}

pub(super) fn held_pair(count: usize, tree: &Tree, c: &Carry, ends: [Id; 2]) -> Option<Holds> {
    if count != 2
        || c.hoist.is_some()
        || !c.back
        || c.across
        || !c.sides.is_empty()
        || c.held.is_none()
    {
        return None;
    }
    let h = holds_on(tree, c.activity)?;
    if h.load != c.board || h.phase != grips::CARRY || h.holds.len() != 2 {
        return None;
    }
    for body in ends {
        h.of(body)?;
        let bond = sim::slots::hands::on_load(tree, body)?;
        if bond.activity != c.activity || bond.load != c.board {
            return None;
        }
    }
    Some(h)
}

pub(super) fn clear(
    tree: &Tree,
    c: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    carry: &Carry,
    samples: [(Vec3, Quat); 2],
    holds: Holds,
    grips: &BTreeMap<String, Vec<Grip>>,
    at:i64, guarded:bool,
) -> bool {
    let Some(board) = tree.handle(carry.board).and_then(|k| tree.node(k)) else {
        return false;
    };
    let Some(slot) = board.place() else {
        return false;
    };
    let entries = grips
        .for_kind(board.kind().as_str())
        .map_or(&[][..], Vec::as_slice);
    let rows = match board.fields().get(&solid::F_SOLIDS) {
        Some(Value::Array(s)) => s.as_slice(),
        None => &[],
        _ => return false,
    };
    let pose = |p: Vec3, q: Quat| {
        Some((
            p.plus(q.rotate(slot.position).ok()?).ok()?,
            q.then(slot.orientation).ok()?,
        ))
    };
    let safe = |h: &grips::Hold| {
        let body = h.body;
        let [a, b] = path(body)?;
        let point = |v| carry_room::point(tree, carry.ground, v, None);
        let (start, end) = (point(a)?, point(b)?);
        if start == end && samples[0] == samples[1] {
            return Some(true);
        }
        let build = c.build(body)?;
        let holder = Stands {
            body,
            feet: start,
            radius: build.size.radius_mm() * 1000,
            height: build.height_mm * 1000,
        };
        let local = |v| slot.position.plus(slot.orientation.rotate(v).ok()?).ok();
        let hands = if crate::assembly::authored_hands(entries, h) {
            h.hands
        } else {
            [h.middle(); 2]
        };
        let support = [
            feet_on(tree, carry.ground, &a)?,
            feet_on(tree, carry.ground, &b)?,
        ];
        let contacts=[local(hands[0])?,local(hands[1])?];
        let reaches=carry_room::reaches(support,sim::slots::standing_reach(build),contacts,samples)?;
        let mut reach=Vec::new();
        for ((p,q),f) in samples.into_iter().zip(support) {
            for hand in contacts {
                let delta=p.plus(q.rotate(hand).ok()?).ok()?.minus(f).ok()?;
                reach.push(((i128::from(delta.x).pow(2)+i128::from(delta.z).pow(2)).isqrt(),delta.y));
            }
        }
        let read=|row:Option<&Value>|{
            let shape=|p,q|{
                let (at,rot)=pose(p,q)?;
                if let Some(row)=row{solid::row_corners(row,at,rot).ok()}
                else{solid::corners(carry.load.middle,carry.load.half,at,rot).ok()}
            };
            let mut depth=Vec::new();
            for ((p,q),feet) in samples.into_iter().zip([start,end]){
                depth.push(sim::activity::carry::clear::box_depth(shape(p,q).unwrap(),&Stands{feet,..holder}).unwrap());
            }
            (depth,keeps_clear(samples,holder,end,slot.position,shape))
        };
        let full=read(None);
        let material=rows.iter().map(|r|read(Some(r))).collect::<Vec<_>>();
        let clear=reaches && full.1==Some(true) && material.iter().all(|v|v.1==Some(true));
        if carry.board.counter()==74 || carry.board.counter()==75 || !clear{
            eprintln!("DEPTH PROBE {} {} {} {} {} {} {} {} {} {} feet {:?} reach {:?} {} {:?} full {:?} material {:?} clear {} protected {guarded} input {:?}",at/50000,carry.board.counter(),body.counter(),board.kind().as_str(),start.x,start.z,end.x,end.z,samples[0].1==samples[1].1,crate::assembly::authored_hands(entries,h),support,reach,reaches,samples,full,material,clear,c.input(body).map(|v|v.velocity));
        }
        Some(clear)
    };
    holds.holds.iter().map(|h|safe(h)==Some(true)).fold(true,|a,b|a&&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    #[test]
    fn i9422_the_fixed_leg_survives_the_last_order_only_on_those_ends() {
        let id = |n| Id::new(Scope([0x67; 16]), n).unwrap();
        let ends = [id(1), id(2)];
        let board = id(3);
        let mut leg = Led {
            front: id(2),
            walk: id(4),
            turn: None,
            out: 0,
            out_from: 0,
            goal: None,
            from: 0,
            fixed: Some(FixedPair {
                board,
                ends,
                back_leads: true,
            }),
        };
        // No running order can be required for this check.
        assert!(leg.covers(board, ends));
        assert!(!leg.covers(id(5), ends));
        assert!(!leg.covers(board, [id(5), id(2)]));
        assert!(!leg.covers(board, [id(1), id(5)]));
        assert!(!leg.covers(board, [id(2), id(1)]));
        leg.front = id(1);
        assert!(!leg.covers(board, ends));
        leg.front = id(2);
        leg.out = 1;
        assert!(!leg.covers(board, ends));
        leg.out = 0;
        leg.fixed = None;
        assert!(!leg.covers(board, ends));
    }
}
