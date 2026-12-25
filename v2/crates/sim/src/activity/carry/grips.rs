//! Who holds which grip (#5067 item 1): the carry's own rule ([`Load::of`]'s grips, [`Load::side_places`]'s order),
//! said once per carrier and kept on the carry's node, so a page can put each carrier's two hands on its grip.
//!
//! - **The rule** ([`assign`]): the load's two outermost grips along its own long axis are its ends' (as
//!   [`Load::of`] has them), the back taking the one nearer the carry's back as the load is held in its slot, the front
//!   the other; each of its grips between them ([`INNER`] at most) goes to a side carrier, the sides in order along the
//!   load with the grips in order along it (E202, #7604, [`super::pair_sides`], as the lift checks it),
//!   so a side beside a grip holds that grip whichever end the opener took. A load lifted the other way round ([`Load::reversed`]) or taken turned as it
//!   lay is read as it is held, so its back carrier holds the grip at its back.
//! - **Kept, not renumbered.** The holds are written on the carry's activity node ([`F_GRIPS`]) and said to its
//!   audience ([`GRIPS`]) whenever they change: at the lift ([`CARRY`]), a take ([`LIFT`] on its track, [`CARRY`] once
//!   lifted), a seating's set-in and its way back
//!   ([`SET_IN`], [`RETURN`], each with when its track ends), a carry taken up again ([`CARRY`]), a part seated that
//!   its crew stays on holding ([`HELD`]) and its end ([`RELEASED`], the last holds kept so a page can show the hands
//!   letting go). A carrier who leaves while the crew goes on holding takes only its own hold away: every other carrier
//!   keeps its grip. The node is in the log, so the holds are there after a restart.
//! - **What a hold says** ([`Hold`]): the carrier's body, its grip (the entry's point name, said as `point:<name>`), the
//!   grip's point and its two hands' points, each µm in the load's own frame (its entry's frame: x and z centred, y from
//!   its floor up). A lying grip may state a centered `hand_offsets_mm` pair in its own frame. Otherwise the hands
//!   are [`HAND_HALF`] either side along the long axis, kept within its length. An end carrier holds at its grip, a
//!   side carrier at the grip's edge on the side it stands. The hands
//!   are in the order they lie along the carry, from its back toward its front, so a page gives each to the hand on that
//!   side of the body as it is drawn. A hand's target is the load's drawn pose times its point. A load that stands as
//!   it is held (a frame taken standing) is taken along the line its carriers stand on: its front and its back each
//!   hold its edge on that line toward them (a rack frame's post, a timber bent's: the outermost member of a part
//!   whose bounds are its own), [`STAND_HOLD`] up it from its foot, its hands [`STAND_HAND_HALF`] above and below
//!   (#5067: the edge, not the grip's distance along the line, which lay in the air between a bent's posts; and at a
//!   height a standing body's hands reach with the load lifted [`super::STAND_LIFT`]: 1.05 m and 1.35 m above the
//!   ground, not at the load's foot). A
//!   side's stays where its grip lies along the line.
//!
//! The word and the field, `{1: activity, 2: load, 3: phase, 4: since µs (the phase's start, or a carrier's leave),
//! 5?: until µs, 6: [hold, ...]}`, a hold
//! `{1: body, 2: point:<grip>, 3: [x, y, z], 4: [[x, y, z], [x, y, z]]}`. B9's board, a load of no entry, has no grips:
//! its holds are empty.

use std::collections::BTreeMap;

use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;

use super::{INNER, Load, R, pose_refusal};

/// The carry's activity node's field that holds who holds which grip.
pub const F_GRIPS: u64 = 6;
/// The world's word each time the holds or their phase change, to the carry's audience.
pub const GRIPS: &str = "souls:carry-grips";
/// How far either side of where a carrier holds its load its two hands are, along the load's long axis, µm (#5067:
/// 0.1 m; at 0.2 m the far hand was 0.55 m ahead of an end carrier, beyond a standing body's arm).
pub const HAND_HALF: i64 = 100_000;
/// How far either side of where it is held a load that stands has its carrier's two hands, up and down it, µm: 0.9 m
/// and 1.2 m up it.
pub const STAND_HAND_HALF: i64 = 150_000;

/// How far up from its foot a load that stands as it is held is held, µm (#5067), or at its top when it is shorter: its
/// two hands [`STAND_HAND_HALF`] below and above that. A frame taken standing is lifted [`super::STAND_LIFT`] (its
/// foot 0.15 m above its carriers' feet), so its hands are 1.05 m and 1.35 m above the ground, where a standing body
/// holds it upright.
pub const STAND_HOLD: i64 = 1_050_000;

/// How high above a standing part's foot each holder's two hands are, µm (#5067): on its end, where a standing body
/// holds a frame upright (not on all fours at the foot, nor overhead).
pub const HOLD_HANDS: [i64; 2] = [1_050_000, 1_350_000];

/// How far beyond a standing part's end its holders stand, µm (#5067, E209): beside it in its own plane, never where a
/// part joining its faces goes.
pub const HOLD_STAND: i64 = 350_000;

/// How far below the holder above it on the same end of a standing part a further holder's hands are, µm (#9152): a
/// crew of more than two has two on an end, and no two hands share a place.
pub const HOLD_BELOW: i64 = 400_000;

/// The holds of a standing part's holders ([`HELD`], after a put or a raise; #5067, E209): each holder keeps its end
/// (the side of the part its hands are on now) and holds it there, in the part's own plane, as it is held when carried
/// standing ([`assign`]): both hands on that end's outer edge at [`HOLD_HANDS`] above its foot, the lower first. `half`
/// is half the part in its own frame, its plane its x and y. In a crew of more than two (#9152), of two holders on one end
/// the one whose hands are higher now keeps that place, and the other's are [`HOLD_BELOW`] under it, so their hands
/// never cross; a crew of two is held as it always was.
pub fn standing(holds: &[Hold], half: Vec3) -> Vec<Hold> {
    let minus = |h: &Hold| h.hands[0].x + h.hands[1].x < 0;
    let up = |h: &Hold| h.hands[0].y + h.hands[1].y;
    holds
        .iter()
        .map(|h| {
            // How many on its end hold higher than it now, in a crew of more than two. A crew of two keeps the one
            // standing height it always had, on one end or two.
            let above = holds
                .iter()
                .filter(|o| holds.len() > 2 && minus(o) == minus(h) && up(o) > up(h))
                .count() as i64;
            let x = half.x * if minus(h) { -1 } else { 1 };
            Hold {
                hands: HOLD_HANDS.map(|y| Vec3::new(x, (y - above * HOLD_BELOW).max(0), 0)),
                ..h.clone()
            }
        })
        .collect()
}

/// Where the holder of `hold` (a [`standing`] hold) stands in the part's own frame, and the point it faces (#5067,
/// E209): [`HOLD_STAND`] beyond the end its hands are on, in the part's plane, on the floor, facing that end.
pub fn stance(hold: &Hold) -> (Vec3, Vec3) {
    stance_at(hold, HOLD_STAND)
}

/// Keep the same space between a standing part and a wider holder's edge.
/// The contact stays on the part, including when it is turned in the world.
pub fn stance_for(hold: &Hold, size: Size) -> Option<(Vec3, Vec3)> {
    let distance = HOLD_STAND + size.reach_more_mm() * 1000;
    (distance <= super::GRIP_REACH).then(|| stance_at(hold, distance))
}

/// Where the holder of `hold` (a [`standing`] hold) stands when its load's entry says (`crew.hold_mm`, #9070, #9091),
/// in the part's own frame, and the point it faces: `said`, the entry's place for the end its hands are on (the left's
/// at its - end), µm, as far along the part's x as `said`'s |x|, a body larger than standard as much farther out as it
/// reaches more (as [`stance_for`] keeps its gap to the edge), and `said`'s |z| off the part's plane on `side`'s side
/// (its sign; none is +). The world's build and its holding stance read this one rule. A Soul's client walks a
/// standing part's holder there too, seated or not (`carry.mjs`, `holdSpot`, #9114), but always to a standard body's
/// place: no client is told its body's size, so it leaves out a larger body's extra reach. None beyond a grip's reach
/// of its hands.
pub fn stance_said(hold: &Hold, size: Size, said: Vec3, side: i64) -> Option<(Vec3, Vec3)> {
    let hand = hold.hands[0];
    let out = if hand.x < 0 { -1 } else { 1 };
    let along = said.x.abs().checked_add(size.reach_more_mm() * 1000)?;
    let across = if side < 0 { -1 } else { 1 };
    let at = Vec3::new(out * along, 0, across * said.z.abs());
    (crate::spots::flat(at, Vec3::new(hand.x, 0, hand.z)) <= super::GRIP_REACH)
        .then_some((at, Vec3::new(hand.x, 0, 0)))
}

fn stance_at(hold: &Hold, distance: i64) -> (Vec3, Vec3) {
    let x = hold.hands[0].x;
    let out = if x < 0 { -1 } else { 1 };
    (Vec3::new(x + out * distance, 0, 0), Vec3::new(x, 0, 0))
}

/// The phases a carry's holds are in: on a take's track into their hands, carried, on a seating's set-in track, on
/// its way back, let go.
pub const LIFT: &str = "souls:lift";
pub const CARRY: &str = "souls:carry";
pub const SET_IN: &str = "souls:set-in";
pub const RETURN: &str = "souls:return";
/// A restarted slide has released redundant contacts and depends on continuous
/// bearing. Keep checking the remaining hands until the load really transfers.
pub const SUPPORTED_RETURN: &str = "souls:supported-return";
pub const RELEASED: &str = "souls:released";
/// Seated and still held by its crew (a frame in its bay, held until it is braced).
pub const HELD: &str = "souls:held";
/// A grip is said by its entry's point name after this (a part's texts are all `namespace:name`).
pub const POINT: &str = "point:";

/// A grip of a load's entry: its point's name, the point in the load's own frame (µm), and where it lies along the
/// load's long axis from its middle (µm), as [`Load::of`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grip {
    pub name: String,
    pub at: Vec3,
    pub along: i64,
    /// Optional centered hand offsets for a lying hold, in the part's own frame, µm.
    pub hand_offsets: Option<[Vec3; 2]>,
}

/// The role of a point where a member apart from the crew takes a load over on its way (#9142). The carry's own rule
/// ([`Load::of`], [`assign`]) passes it over: it is no carrier's hold and moves no carrier's place.
pub const HAND_OVER: &str = "hand_over";

/// Its entry's grips, in [`Load::of`]'s order: along its long axis from the back, then by name. None for an entry
/// that is not a load.
pub fn grips_of(entry: &Json) -> Result<Vec<Grip>, String> {
    points_in(entry, "grip")
}

/// Its entry's [`HAND_OVER`] points, in the same order; most loads have none. A member apart from the crew takes one of
/// these or a grip its crew has let go.
pub fn hand_overs_of(entry: &Json) -> Result<Vec<Grip>, String> {
    points_in(entry, HAND_OVER)
}

/// Its entry's points of `role`, in [`grips_of`]'s order.
fn points_in(entry: &Json, role: &str) -> Result<Vec<Grip>, String> {
    // The axis and the middle as `Load::of` takes them (its longest side; the entry's y from the floor up).
    let load = Load::of(entry)?;
    let axis = if load.long.x != 0 {
        0
    } else if load.long.y != 0 {
        1
    } else {
        2
    };
    let middle = [0, load.middle.y, 0][axis];
    let mut grips = Vec::new();
    for (name, p) in entry.get("points").and_then(Json::obj).unwrap_or(&[]) {
        let hand_offsets = read_hand_offsets(p).map_err(|why| format!("grip {name}: {why}"))?;
        if p.get("role").and_then(Json::str) != Some(role) {
            continue;
        }
        let at = p.get("at_mm").and_then(Json::arr);
        let mm = |k: usize| match at?.get(k)? {
            Json::Int(n) => i64::try_from(*n).ok()?.checked_mul(1000),
            _ => None,
        };
        let (Some(x), Some(y), Some(z)) = (mm(0), mm(1), mm(2)) else {
            continue;
        };
        let at = Vec3::new(x, y, z);
        grips.push(Grip {
            name: name.clone(),
            at,
            along: [at.x, at.y, at.z][axis] - middle,
            hand_offsets,
        });
    }
    grips.sort_by(|a, b| (a.along, &a.name).cmp(&(b.along, &b.name)));
    Ok(grips)
}

/// An authored lying pair is exact: malformed present data never falls back to generated hands.
fn read_hand_offsets(point: &Json) -> Result<Option<[Vec3; 2]>, String> {
    let Some(value) = point.get("hand_offsets_mm") else {
        return Ok(None);
    };
    let role = point.get("role").and_then(Json::str);
    if !matches!(role, Some("grip" | HAND_OVER)) {
        return Err("only a grip or a hand_over point declares hand_offsets_mm".into());
    }
    let bad = || {
        "hand_offsets_mm is two centered three-integer vectors convertible to micrometres"
            .to_owned()
    };
    let pair = value.arr().filter(|a| a.len() == 2).ok_or_else(bad)?;
    let vector = |v: &Json| -> Result<Vec3, String> {
        let a = v.arr().filter(|a| a.len() == 3).ok_or_else(bad)?;
        let coordinate = |v: &Json| match v {
            Json::Int(n) => i64::try_from(*n)
                .ok()
                .and_then(|n| n.checked_mul(1000))
                .ok_or_else(bad),
            _ => Err(bad()),
        };
        Ok(Vec3::new(
            coordinate(&a[0])?,
            coordinate(&a[1])?,
            coordinate(&a[2])?,
        ))
    };
    let a = vector(&pair[0])?;
    let b = vector(&pair[1])?;
    if [(a.x, b.x), (a.y, b.y), (a.z, b.z)]
        .iter()
        .any(|(a, b)| i128::from(*a) + i128::from(*b) != 0)
    {
        return Err(bad());
    }
    Ok(Some([a, b]))
}

/// One carrier's hold: its body, its grip's name, the grip's point and its two hands' points (µm, the load's own
/// frame), the hands from the carry's back toward its front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub body: Id,
    pub grip: String,
    pub at: Vec3,
    pub hands: [Vec3; 2],
}

impl Hold {
    /// Where the carrier holds the load: the middle of its two hands, µm in the load's own frame. A carrier's reach of
    /// its hold is measured to here, at a take, a lift and a seating alike (#5067).
    pub fn middle(&self) -> Vec3 {
        let [a, b] = self.hands;
        Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2)
    }

    /// The hands this hold takes (#8800, [`hands_of`]).
    pub fn needs(&self) -> usize {
        hands_of(self.hands)
    }
}

/// #9096: who holds `part`, by a crew's holds `holds` (its field [`F_GRIPS`]): the bodies they name while they are on
/// `part` and not [`RELEASED`]. Holds released, or on another load, hold nothing: an empty set. `None` when the crew
/// has said no holds at all, which holds nothing either (#9110: every crew on a standing part says its holds, a hold
/// crew made by an offer as it starts); the engine keeps a crew's join order then. The one reading of holders: B18
/// ([`crate::structure`]), a kept leave's lay-down and the page's hands all ask it.
pub fn holders_of(holds: Option<&Holds>, part: Id) -> Option<std::collections::BTreeSet<Id>> {
    let h = holds?;
    Some(match h.load == part && h.phase != RELEASED {
        true => h.holds.iter().map(|x| x.body).collect(),
        false => std::collections::BTreeSet::new(),
    })
}

/// #9096: `members` (bodies, in the order they joined) with those whose hands are on `part`, by [`holders_of`], first:
/// a crew's front and back are its first two holders, never a member that joined holding nothing of it. The holders
/// in their holds' order (front, back, then sides, as [`assign`] says them), so an end keeps the grip it has; the rest
/// as they joined. With no holds said, as they joined.
pub fn holders_first(members: &[Id], holds: Option<&Holds>, part: Id) -> Vec<Id> {
    let Some(on) = holders_of(holds, part) else {
        return members.to_vec();
    };
    let (mut out, rest): (Vec<Id>, Vec<Id>) = members.iter().partition(|b| on.contains(b));
    let at = |b: &Id| holds.and_then(|h| h.holds.iter().position(|x| x.body == *b));
    out.sort_by_key(at);
    out.extend(rest);
    out
}

/// How many hands a grip with these two hand points takes (#8800): two, or one where its entry puts both at one point
/// (`hand_offsets_mm` of two zero vectors).
pub fn hands_of([a, b]: [Vec3; 2]) -> usize {
    if a == b { 1 } else { 2 }
}

/// A carry's holds as said: its load, its phase, since when, until when (a track's end), and each carrier's hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holds {
    pub load: Id,
    pub phase: String,
    pub since: Micros,
    pub until: Option<Micros>,
    pub holds: Vec<Hold>,
}

fn int(v: i64) -> Value {
    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
}

fn read_int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

fn point(v: Vec3) -> Value {
    Value::Array(vec![int(v.x), int(v.y), int(v.z)])
}

fn read_point(v: &Value) -> Option<Vec3> {
    match v {
        Value::Array(a) => match a.as_slice() {
            [x, y, z] => Some(Vec3::new(read_int(x)?, read_int(y)?, read_int(z)?)),
            _ => None,
        },
        _ => None,
    }
}

impl Holds {
    /// The word's fields, and the node's field's value: `{1: activity, 2: load, 3: phase, 4: since, 5?: until, 6:
    /// holds}`.
    pub fn fields(&self, activity: Id) -> R<BTreeMap<u64, Value>> {
        let phase = Name::new(&self.phase).ok_or_else(|| replica::effects::Refusal {
            name: "carry-grips",
            detail: format!("the phase {}", self.phase),
        })?;
        let mut holds = Vec::new();
        for h in &self.holds {
            let grip = Name::new(&format!("{POINT}{}", h.grip)).ok_or_else(|| {
                replica::effects::Refusal {
                    name: "carry-grips",
                    detail: format!("the grip {}", h.grip),
                }
            })?;
            holds.push(Value::Map(BTreeMap::from([
                (1, h.body.to_value()),
                (2, Value::Text(grip)),
                (3, point(h.at)),
                (4, Value::Array(vec![point(h.hands[0]), point(h.hands[1])])),
            ])));
        }
        let mut f = BTreeMap::from([
            (1, activity.to_value()),
            (2, self.load.to_value()),
            (3, Value::Text(phase)),
            (4, int(self.since)),
            (6, Value::Array(holds)),
        ]);
        if let Some(u) = self.until {
            f.insert(5, int(u));
        }
        Ok(f)
    }

    /// The holds read back from a node's field ([`F_GRIPS`]); None when it holds none or is malformed.
    pub fn read(v: &Value) -> Option<Holds> {
        let Value::Map(m) = v else { return None };
        let id = |v: &Value| replica::effects::read_id(v).ok();
        let Value::Text(phase) = m.get(&3)? else {
            return None;
        };
        let Value::Array(hs) = m.get(&6)? else {
            return None;
        };
        let mut holds = Vec::new();
        for h in hs {
            let Value::Map(h) = h else { return None };
            let (Value::Text(grip), Value::Array(hands)) = (h.get(&2)?, h.get(&4)?) else {
                return None;
            };
            let [a, b] = hands.as_slice() else {
                return None;
            };
            holds.push(Hold {
                body: id(h.get(&1)?)?,
                grip: grip.as_str().strip_prefix(POINT)?.to_owned(),
                at: read_point(h.get(&3)?)?,
                hands: [read_point(a)?, read_point(b)?],
            });
        }
        Some(Holds {
            load: id(m.get(&2)?)?,
            phase: phase.as_str().to_owned(),
            since: read_int(m.get(&4)?)?,
            until: m.get(&5).and_then(read_int),
            holds,
        })
    }

    /// The hold of `body`, if it holds the load.
    pub fn of(&self, body: Id) -> Option<&Hold> {
        self.holds.iter().find(|h| h.body == body)
    }
}

/// The inverse turn of `q` in its one byte form: its conjugate, or, for a half turn (w 0, whose conjugate the sign rule
/// refuses), the same turn with every sign changed: a half turn is its own inverse (#5629).
fn conj(q: Quat) -> R<Quat> {
    let [w, x, y, z] = q.parts();
    Quat::new(w, -x, -y, -z)
        .or_else(|_| Quat::new(-w, x, y, z))
        .map_err(pose_refusal)
}

/// The two hands of a hold of `load` at `contact` (its own frame, µm): its grip's authored pair (`offsets`) about it,
/// else `apart` either side along the load's long axis, kept within its length.
fn hands_about(
    load: &Load,
    contact: Vec3,
    offsets: Option<[Vec3; 2]>,
    apart: i64,
) -> R<(Vec3, Vec3)> {
    if let Some([a, b]) = offsets {
        return Ok((
            contact.plus(a).map_err(pose_refusal)?,
            contact.plus(b).map_err(pose_refusal)?,
        ));
    }
    let unit = {
        let l = load.long;
        let m = l.x.abs().max(l.y.abs()).max(l.z.abs()).max(1);
        Vec3::new(
            l.x * 1_000_000 / m,
            l.y * 1_000_000 / m,
            l.z * 1_000_000 / m,
        )
    };
    let dot = |a: Vec3, b: Vec3| {
        (i128::from(a.x) * i128::from(b.x)
            + i128::from(a.y) * i128::from(b.y)
            + i128::from(a.z) * i128::from(b.z))
            / 1_000_000
    };
    let middle = i64::try_from(dot(load.middle, unit)).unwrap_or(0);
    let t = i64::try_from(dot(contact, unit)).unwrap_or(0) - middle;
    let half = load.half_length;
    let hand = |d: i64| {
        let to = (t + d).clamp(-half, half) - t;
        let s = |v: i64| i64::try_from(i128::from(v) * i128::from(to) / 1_000_000).unwrap_or(0);
        Vec3::new(
            contact.x + s(unit.x),
            contact.y + s(unit.y),
            contact.z + s(unit.z),
        )
    };
    Ok((hand(-apart), hand(apart)))
}

/// #9131: the hold of one who takes grip `g` of `load` on a way under way, the load lying as it is held at `held` (its
/// position and turn in the carry's frame): at the grip itself, its hands as an end carrier's ([`assign`]).
pub fn hold_at(g: &Grip, load: &Load, held: (Vec3, Quat), body: Id) -> R<Hold> {
    let x = |p: Vec3| -> R<i64> { Ok(held.1.rotate(p).map_err(pose_refusal)?.x + held.0.x) };
    let (a, b) = hands_about(load, g.at, g.hand_offsets, HAND_HALF)?;
    let hands = if x(b)? < x(a)? { [b, a] } else { [a, b] };
    Ok(Hold {
        body,
        grip: g.name.clone(),
        at: g.at,
        hands,
    })
}

/// Each carrier's hold of `load` (its kind's `grips`, [`grips_of`]), the load held at `held` in its carry's slot (its
/// position and turn in the carry's frame, µm), by the carry's rule (see the module's notes): `front` and `back` its
/// ends, `sides` its side carriers in join order with where each stands in the carry's frame (`[along, across]` µm,
/// [`super::Carry::place_of`]). A load of no grips has no holds; a side past its grips holds nothing.
pub fn assign(
    grips: &[Grip],
    load: &Load,
    held: (Vec3, Quat),
    front: Id,
    back: Id,
    sides: &[(Id, [i64; 2])],
) -> R<Vec<Hold>> {
    let n = grips.len();
    if n < 2 {
        return Ok(Vec::new());
    }
    // Where along the carry, from its back toward its front, a point of the load lies as it is held.
    let x = |p: Vec3| -> R<i64> { Ok(held.1.rotate(p).map_err(pose_refusal)?.x + held.0.x) };
    let (first, last) = (&grips[0], &grips[n - 1]);
    let (back_grip, front_grip) = if x(last.at)? < x(first.at)? {
        (last, first)
    } else {
        (first, last)
    };
    // The grips between, as many as `Load::of` keeps, in the load's own order.
    let inner: Vec<&Grip> = grips[1..n - 1].iter().take(INNER).collect();
    // A load that stands as it is held (a frame taken standing) is taken along the line its carriers stand on: its
    // front and its back at its edge on that line, a side where its grip lies along it and at the load's edge on the
    // side it stands, each [`STAND_HOLD`] up it from its foot.
    let standing = load.lies_along(held.1)?.is_none();
    let middle_c = held
        .0
        .plus(held.1.rotate(load.middle).map_err(pose_refusal)?)
        .map_err(pose_refusal)?;
    let mut ext = Vec3::ZERO;
    for k in 0..8 {
        let s = |b: i64, v: i64| if k & b == 0 { v } else { -v };
        let h = load.half;
        let c = held
            .1
            .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
            .map_err(pose_refusal)?;
        ext = Vec3::new(
            ext.x.max(c.x.abs()),
            ext.y.max(c.y.abs()),
            ext.z.max(c.z.abs()),
        );
    }
    let stood_at = |g: &Grip, across: Option<i64>| -> R<Vec3> {
        let z = match across {
            Some(c) if c < 0 => middle_c.z - ext.z,
            Some(_) => middle_c.z + ext.z,
            None => middle_c.z,
        };
        // Its front and its back at its edge on the line, toward each; a side where its grip lies along it.
        let along = match across {
            None if g.along < 0 => -ext.x,
            None => ext.x,
            Some(_) => g.along.clamp(-ext.x, ext.x),
        };
        let c = Vec3::new(
            middle_c.x + along,
            (middle_c.y - ext.y + STAND_HOLD).min(middle_c.y + ext.y),
            z,
        );
        conj(held.1)?
            .rotate(c.minus(held.0).map_err(pose_refusal)?)
            .map_err(pose_refusal)
    };
    let hold = |body: Id, g: &Grip, across: Option<i64>| -> R<Hold> {
        // A side carrier holds at the load's edge on the side it stands, level with its grip along the load.
        let contact = match across {
            _ if standing => stood_at(g, across)?,
            Some(c) => {
                let a = conj(held.1)?
                    .rotate(Vec3::new(0, 0, if c < 0 { -1_000_000 } else { 1_000_000 }))
                    .map_err(pose_refusal)?;
                let h = load.half;
                let e = (i128::from(h.x) * i128::from(a.x).abs()
                    + i128::from(h.y) * i128::from(a.y).abs()
                    + i128::from(h.z) * i128::from(a.z).abs())
                    / 1_000_000;
                // How far its grip already lies toward that side from the load's middle: one on the centre line (a
                // beam's) not at all, one at an edge (a sheet's side grip) the whole half extent, or as far the other
                // way. The contact is at the edge on the carrier's side either way, never half an extent past the grip.
                let m = load.middle;
                let out = (i128::from(g.at.x - m.x) * i128::from(a.x)
                    + i128::from(g.at.y - m.y) * i128::from(a.y)
                    + i128::from(g.at.z - m.z) * i128::from(a.z))
                    / 1_000_000;
                let s = |v: i64| i64::try_from(i128::from(v) * (e - out) / 1_000_000).unwrap_or(0);
                Vec3::new(g.at.x + s(a.x), g.at.y + s(a.y), g.at.z + s(a.z))
            }
            None => g.at,
        };
        let apart = if standing { STAND_HAND_HALF } else { HAND_HALF };
        let (a, b) = hands_about(load, contact, g.hand_offsets.filter(|_| !standing), apart)?;
        let hands = if x(b)? < x(a)? { [b, a] } else { [a, b] };
        Ok(Hold {
            body,
            grip: g.name.clone(),
            at: g.at,
            hands,
        })
    };
    let mut out = vec![hold(front, front_grip, None)?, hold(back, back_grip, None)?];
    // E202 (#5424, #7604): the sides hold the grips between the ends in order along the carry (`super::pair_sides`, as
    // the lift checks it), not the k-th to join the k-th grip.
    // A grip off the load's centre line (a sheet's, on its edge) only to a side on its own side of the carry. That line is
    // the load's own long axis as it lies here, not the carriers': one of them a little off its place turns theirs
    // against it, and a grip far from the middle would count as one at an edge.
    let axis = (load.lies_along(held.1)?).map(|[u, w]| if u < 0 { [-u, -w] } else { [u, w] });
    let across = |g: &Grip| -> R<i64> {
        let d = g.at.minus(load.middle).map_err(pose_refusal)?;
        let d = held.1.rotate(d).map_err(pose_refusal)?;
        let [u, w] = axis.unwrap_or([1, 0]);
        let cross = i128::from(u) * i128::from(d.z) - i128::from(w) * i128::from(d.x);
        Ok(i64::try_from(cross / i128::from(super::len([u, w]).max(1))).unwrap_or(0))
    };
    let along: Vec<(i64, i64)> = inner
        .iter()
        .map(|g| Ok((x(g.at)?, across(g)?)))
        .collect::<R<_>>()?;
    let stood: Vec<(i64, i64)> = sides.iter().map(|(_, p)| (p[0], p[1])).collect();
    for ((body, place), k) in sides.iter().zip(super::pair_sides_across(&along, &stood)) {
        if let Some(k) = k {
            out.push(hold(*body, inner[k], Some(place[1]))?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;
    use replica::rules::json;

    fn entry(family: &str, kind: &str) -> Json {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(family)
            .join(format!("{kind}.json"));
        json::parse(&std::fs::read_to_string(p).expect("the entry")).expect("json")
    }

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).expect("an id")
    }

    /// Every load the crews carry (racks, the shade, the loading spot's): its grips in `Load::of`'s order.
    const LOADS: [(&str, &str); 9] = [
        ("construction", "rack_beam"),
        ("construction", "rack_upright"),
        ("construction", "rack_upright_6m"),
        ("construction", "timber_bundle"),
        ("construction", "generator"),
        ("construction", "pallet_crates"),
        ("carpentry", "timber_rail"),
        ("carpentry", "timber_bent"),
        ("carpentry", "shade_cloth"),
    ];

    #[test]
    fn a_loads_grips_are_in_its_carrys_order() {
        for (family, kind) in LOADS {
            let e = entry(family, kind);
            let load = Load::of(&e).expect("a load");
            let g = grips_of(&e).expect("its grips");
            assert_eq!(g.first().map(|g| g.along), Some(load.grips[0]), "{kind}");
            assert_eq!(g.last().map(|g| g.along), Some(load.grips[1]), "{kind}");
            let inner: Vec<i64> = g[1..g.len() - 1].iter().map(|g| g.along).collect();
            let kept: Vec<i64> = load.inner.iter().flatten().copied().collect();
            assert_eq!(inner, kept, "{kind}");
        }
    }

    fn names(h: &[Hold]) -> Vec<&str> {
        h.iter().map(|h| h.grip.as_str()).collect()
    }

    /// A sheet's side grips lie on its two long edges, two at each place along it. A crew of six, its four sides two
    /// on each side of the carry: each side holds a grip on its own side, at the sheet's edge there, either way round.
    /// On main a side's contact was half the sheet's width past its grip (the sheet's middle, or 0.6 m out in the air),
    /// and a side could be given the grip on the far edge.
    #[test]
    fn a_side_holds_a_sheets_edge_on_its_own_side_either_way_round() {
        let e = entry("construction", "plywood_sheet");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        assert_eq!(g.len(), 6, "two ends and four side grips");
        let sides = [
            (id(3), [-500_000, -900_000]),
            (id(4), [-500_000, 900_000]),
            (id(5), [500_000, 900_000]),
            (id(6), [500_000, -900_000]),
        ];
        for load in [load, load.reversed().unwrap()] {
            let held = load.held().unwrap();
            let carry = |p: Vec3| {
                let q = held.1.rotate(p).unwrap();
                (q.x + held.0.x, q.z + held.0.z)
            };
            let h = assign(&g, &load, held, id(1), id(2), &sides).unwrap();
            assert_eq!(h.len(), 6, "every side holds");
            let mut named: Vec<&str> = h.iter().map(|h| h.grip.as_str()).collect();
            named.sort_unstable();
            named.dedup();
            assert_eq!(named.len(), 6, "no grip twice");
            for (body, place) in sides {
                let hold = h.iter().find(|h| h.body == body).unwrap();
                let (grip, hands) = (carry(hold.at), carry(hold.middle()));
                // Its grip on its own side, beside where it stands along the carry.
                assert_eq!(grip.1 > 0, place[1] > 0, "{}: {grip:?}", hold.grip);
                assert_eq!(grip.0 > 0, place[0] > 0, "{}: {grip:?}", hold.grip);
                // Its hands on the sheet's edge on that side (1219 mm across), not its middle nor past it.
                assert!(
                    (hands.1.abs() - 609_500).abs() <= 1_000 && (hands.1 > 0) == (place[1] > 0),
                    "{}: {hands:?}",
                    hold.grip
                );
                assert!(
                    (hands.0 - grip.0).abs() <= 1_000,
                    "{}: {hands:?}",
                    hold.grip
                );
            }
            // Where the world stands its sides (`Load::side_places`), the lift's own check pairs them the same way
            // and finds each within reach of its grip.
            let stood: Vec<(Id, [i64; 2])> = load
                .side_places()
                .into_iter()
                .enumerate()
                .map(|(k, p)| (id(k as u64 + 3), p))
                .collect();
            let [b, f] = load.places();
            let axis = Some([load.half_length, 0]);
            let lift = load.check_sides(6, [f, 0], [b, 0], [0, 0], axis, &stood, &g);
            assert!(lift.is_ok(), "{lift:?}");
            let h = assign(&g, &load, held, id(1), id(2), &stood).unwrap();
            for (body, place) in stood {
                let hold = h.iter().find(|h| h.body == body).expect("it holds");
                assert_eq!(carry(hold.at).1 > 0, place[1] > 0, "{}", hold.grip);
            }
            // Three sides on one edge, which has two grips: the one left with none is refused at the lift and told
            // the place beside a free grip on the other edge. It is not let through to walk along holding nothing.
            let off = load.half_width + crate::activity::carry::SIDE_REACH;
            let edge: Vec<(Id, [i64; 2])> = [-500_000, 0, 500_000]
                .into_iter()
                .enumerate()
                .map(|(k, x)| (id(k as u64 + 3), [x, off]))
                .collect();
            let no = load
                .side_grips(5, [f, 0], [b, 0], [0, 0], axis, &edge, &g)
                .unwrap_err();
            let crate::activity::carry::NoLift::OffGrip(no) = no else {
                panic!("a fact beside the words: {no:?}")
            };
            assert_eq!(no.name, "carry-grip-out-of-reach");
            assert_eq!(
                no.who,
                crate::activity::carry::Holder::Side(id(4)),
                "{}",
                no.words
            );
            assert_eq!(
                no.to[1], -off,
                "beside a free grip on the other edge: {}",
                no.words
            );
            assert_eq!(no.to[0].abs(), 500_000, "{}", no.words);
        }
    }

    /// Carriers may stand a little off their places, and the line between the front and the back then lies turned
    /// against the load. A grip on the load's centre line is still on it, however far it is from the middle, and each
    /// side holds the grip it stands beside. (A cloth's grip 0.7 m from its middle counted as one at its edge with the
    /// line turned by 2 degrees, and the side beside it was given another, 0.95 m farther on, out of its reach.)
    #[test]
    fn sides_hold_the_grips_they_stand_beside_with_their_line_turned_against_the_load() {
        let mut held_by_sides = 0;
        for (family, kind) in LOADS.into_iter().chain([("construction", "plywood_sheet")]) {
            let e = entry(family, kind);
            let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
            for load in [load, load.reversed().unwrap()] {
                let held = load.held().unwrap();
                if load.lies_along(held.1).unwrap().is_none() {
                    continue;
                }
                let stood: Vec<(Id, [i64; 2])> = (load.side_places().into_iter())
                    .enumerate()
                    .map(|(k, p)| (id(k as u64 + 3), p))
                    .collect();
                for n in 1..=stood.len() {
                    let by = |held| assign(&g, &load, held, id(1), id(2), &stood[..n]).unwrap();
                    let straight = by(held);
                    assert_eq!(straight.len(), n + 2, "{kind}: each of {n} sides holds");
                    held_by_sides += n;
                    for turned in [-5_000, -2_000, 2_000, 5_000] {
                        let at = Quat::from_yaw_mdeg(turned).unwrap().then(held.1).unwrap();
                        let m = at.rotate(load.middle).unwrap();
                        let turned_by = by((Vec3::new(-m.x, -m.y, -m.z), at));
                        assert_eq!(
                            names(&turned_by),
                            names(&straight),
                            "{kind}, {n} sides, turned by {turned}"
                        );
                    }
                }
            }
        }
        assert!(held_by_sides > 0);
    }

    #[test]
    fn the_back_holds_the_grip_at_the_carrys_back_either_way_round() {
        let e = entry("construction", "rack_beam");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let (front, back, side) = (id(1), id(2), id(3));
        // E202: the side stands beside the grip nearest the carry's back between its ends, and holds that one.
        let sides = [(side, [-650_000, -400_000])];
        let h = assign(&g, &load, load.held().unwrap(), front, back, &sides).unwrap();
        assert_eq!(names(&h), ["grip_r", "grip_l", "grip_l2"]);
        // Lifted the other way round, its + end behind: the front takes the other end.
        let r = load.reversed().unwrap();
        let h = assign(&g, &load, r.held().unwrap(), front, back, &sides).unwrap();
        assert_eq!(names(&h), ["grip_l", "grip_r", "grip_r2"]);
        for hold in &h {
            let [a, b] = hold.hands;
            // Its hands either side of its grip along the beam's length (its z), 0.4 m apart: an end's at its grip, the
            // side's on the beam's edge (it is 51 mm across).
            let x = if hold.body == side { -25_500 } else { 0 };
            assert_eq!(
                (a.x, a.y, b.x, b.y),
                (x, 51_000, x, 51_000),
                "{}",
                hold.grip
            );
            assert_eq!((a.z - b.z).abs(), 2 * HAND_HALF, "{}", hold.grip);
            assert_eq!(a.z + b.z, 2 * hold.at.z);
        }
        // The side stands on the beam's − side across the carry: its hands are on that edge, not through the beam.
        let held = r.held().unwrap();
        let across = |p: Vec3| held.1.rotate(p).unwrap().z + held.0.z;
        let mid = h.iter().find(|h| h.body == side).unwrap();
        assert!(across(mid.hands[0]) <= across(mid.at));
    }

    /// E202 (#5424): the generator lifted the other way round, its sides joined in either order: each side holds the
    /// grip it stands beside, and the lift's check admits them by the same pairing (`super::super::pair_sides`).
    #[test]
    fn e202_sides_hold_the_grip_they_stand_beside_either_way_round_in_either_order() {
        use crate::activity::carry::{Carry, SIDE_REACH};
        let e = entry("construction", "generator");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let r = load.reversed().unwrap();
        let [b, f] = r.places();
        let off = r.half_width + SIDE_REACH;
        // Reversed, its own grip_2 (−0.45 m) is 0.45 m toward the carry's front, grip_3 toward its back.
        let by_2 = (id(3), [450_000, off]);
        let by_3 = (id(4), [-450_000, -off]);
        let (f3, b3) = (Vec3::new(f, 0, 0), Vec3::new(b, 0, 0));
        for (sides, want) in [
            ([by_2, by_3], ["grip_2", "grip_3"]),
            ([by_3, by_2], ["grip_3", "grip_2"]),
        ] {
            let check = r.check_sides(4, [f, 0], [b, 0], [0, 0], None, &sides, &g);
            assert!(check.is_ok(), "{check:?}");
            let places: Vec<(Id, [i64; 2])> = sides
                .iter()
                .map(|(who, p)| (*who, Carry::place_of(f3, b3, Vec3::new(p[0], 0, p[1]))))
                .collect();
            let h = assign(&g, &load, r.held().unwrap(), id(1), id(2), &places).unwrap();
            assert_eq!(names(&h), ["grip_1", "grip_4", want[0], want[1]]);
        }
    }

    #[test]
    fn a_crew_of_six_holds_each_grip_once_in_join_order_hands_within_its_length() {
        for (family, kind) in [
            ("construction", "timber_bundle"),
            ("construction", "rack_beam"),
            ("carpentry", "shade_cloth"),
        ] {
            let e = entry(family, kind);
            let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
            assert_eq!(load.most(), 6, "{kind}: six grips, six carriers");
            let places = load.side_places();
            let sides: Vec<(Id, [i64; 2])> = places
                .iter()
                .enumerate()
                .map(|(k, p)| (id(3 + k as u64), *p))
                .collect();
            let held = load.held().unwrap();
            let h = assign(&g, &load, held, id(1), id(2), &sides).unwrap();
            assert_eq!(h.len(), 6, "{kind}");
            let mut grips: Vec<&str> = names(&h);
            grips.sort_unstable();
            grips.dedup();
            assert_eq!(grips.len(), 6, "{kind}: each grip held once");
            // The sides in join order, from the back toward the front.
            let x = |p: Vec3| held.1.rotate(p).unwrap().x;
            let along: Vec<i64> = h[2..].iter().map(|h| x(h.at)).collect();
            assert!(along.windows(2).all(|w| w[0] < w[1]), "{kind}: {along:?}");
            for hold in &h {
                // Back to front, and within its length.
                assert!(x(hold.hands[0]) <= x(hold.hands[1]), "{kind}");
                for p in hold.hands {
                    assert!(x(p).abs() <= load.half_length, "{kind} {}", hold.grip);
                }
            }
            // Each side's hands at the load's edge on the side it stands (the shade cloth is 1.9 m wide).
            let z = |p: Vec3| held.1.rotate(p).unwrap().z + held.0.z;
            for (hold, (_, place)) in h[2..].iter().zip(&sides) {
                let edge = z(hold.hands[0]);
                assert_eq!(edge.signum(), place[1].signum(), "{kind} {}", hold.grip);
                // The beam stands taller (102 mm) than it is wide (51 mm): its side's edge is half its width.
                let half = if kind == "rack_beam" {
                    25_500
                } else {
                    load.half_width
                };
                assert_eq!(edge.abs(), half, "{kind} {}", hold.grip);
            }
        }
    }

    #[test]
    fn a_frame_taken_standing_is_held_at_its_edges_along_its_carriers_line() {
        let e = entry("construction", "rack_upright");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        // Taken as it stands (a take puts its origin, its foot, at the crew's slot), its width along the carry.
        let h = assign(&g, &load, (Vec3::ZERO, Quat::IDENTITY), id(1), id(2), &[]).unwrap();
        assert_eq!(names(&h), ["grip_high", "grip_low"]);
        for (hold, x) in h.iter().zip([609_500, -609_500]) {
            // At its edge toward the carrier (its post's outer face), its hands 0.9 m and 1.2 m up its post.
            assert_eq!(
                hold.hands,
                [Vec3::new(x, 900_000, 0), Vec3::new(x, 1_200_000, 0)],
                "{}",
                hold.grip
            );
        }
        // Wherever it is held in the slot, the same points of the load: measured up it from its foot.
        let low = (Vec3::new(0, -900_000, 0), Quat::IDENTITY);
        let h = assign(&g, &load, low, id(1), id(2), &[]).unwrap();
        let want = [
            Vec3::new(609_500, 900_000, 0),
            Vec3::new(609_500, 1_200_000, 0),
        ];
        assert_eq!(h[0].hands, want);
        // A timber bent, whose grips lie 0.55 m from its middle, is held at its edge too: its post, not the air
        // between its posts.
        let e = entry("carpentry", "timber_bent");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let h = assign(&g, &load, (Vec3::ZERO, Quat::IDENTITY), id(1), id(2), &[]).unwrap();
        assert_eq!(
            [h[0].middle(), h[1].middle()],
            [
                Vec3::new(900_000, 1_050_000, 0),
                Vec3::new(-900_000, 1_050_000, 0)
            ]
        );
    }

    /// A frame taken standing but turned round, a half turn about up (its rotation's `w` is 0), is held as one taken
    /// the right way round: each carrier at the post on its own side, which is the frame's other post, so its hands are
    /// the same points mirrored across the frame (x and z turned round). Its turn back is not refused by the sign rule
    /// (#5629's fault, at the carry's grips).
    #[test]
    fn a_half_turned_standing_frame_is_held_at_the_posts_toward_its_carriers() {
        let e = entry("construction", "rack_upright");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let half = Quat::new(0, 0, 1 << 30, 0).expect("a half turn about up");
        let ahead = assign(&g, &load, (Vec3::ZERO, Quat::IDENTITY), id(1), id(2), &[]).unwrap();
        let round = assign(&g, &load, (Vec3::ZERO, half), id(1), id(2), &[])
            .expect("a half-turned frame is held");
        assert_eq!(names(&round), names(&ahead));
        for (r, a) in round.iter().zip(&ahead) {
            assert_eq!(r.body, a.body);
            for (p, q) in r.hands.iter().zip(a.hands) {
                for (m, n) in [(p.x, -q.x), (p.y, q.y), (p.z, -q.z)] {
                    assert!(
                        (m - n).abs() <= 2,
                        "{}: {p:?} is not {q:?} turned round",
                        r.grip
                    );
                }
            }
        }
    }

    /// #8446: the same for a crew of two at a lying load's two opposed side holds, from either direction: each
    /// carrier is moved off where its hold is said to be ([`assign`]'s, the middle of its two authored hands), to just
    /// inside and just beyond [`GRIP_REACH`], off its side and along it. The lift's check admits it exactly when that
    /// hold is within reach.
    #[test]
    fn the_lifts_check_and_the_holds_measure_reach_to_the_same_side_hold() {
        use crate::activity::carry::GRIP_REACH;
        let e = json::parse(
            r#"{"geometry":{"bounds_mm":[2600,1980,900]},"points":{
                "low":{"role":"grip","at_mm":[-950,990,-431],"hand_offsets_mm":[[-180,0,0],[180,0,0]]},
                "high":{"role":"grip","at_mm":[950,990,431],"hand_offsets_mm":[[-180,0,0],[180,0,0]]}}}"#,
        )
        .unwrap();
        let g = grips_of(&e).unwrap();
        let (front, back) = (id(1), id(2));
        let far = |a: [i64; 2], b: [i64; 2]| {
            (i128::from(a[0] - b[0]).pow(2) + i128::from(a[1] - b[1]).pow(2)).isqrt() as i64
        };
        for round in [false, true] {
            let load = match round {
                false => Load::of(&e).unwrap(),
                true => Load::of(&e).unwrap().reversed().unwrap(),
            };
            let held = load.held().unwrap();
            let h = assign(&g, &load, held, front, back, &[]).unwrap();
            let said = |who: Id| {
                let hold = h.iter().find(|h| h.body == who).expect("its hold");
                let p = held.1.rotate(hold.middle()).unwrap();
                [held.0.x + p.x, held.0.z + p.z]
            };
            let (fs, bs) = (said(front), said(back));
            assert!(fs[0] > 0 && bs[0] < 0, "the front holds the hold ahead");
            assert!(fs[1] * bs[1] < 0, "on opposite sides");
            for (dx, dz) in [
                (0, 0),
                (0, 484_000),
                (0, 699_000),
                (0, 701_000),
                (495_000, 494_000),
                (496_000, 496_000),
                (-699_000, 0),
                (-701_000, 0),
                (0, -1_000_000),
            ] {
                // Each off its own hold, the same way outward: the load's middle stays between them.
                let out = |s: [i64; 2]| [s[0] + dx * s[0].signum(), s[1] + dz * s[1].signum()];
                let (f, b) = (out(fs), out(bs));
                let within = far(f, fs) <= GRIP_REACH && far(b, bs) <= GRIP_REACH;
                let check = load.check_lift(2, f, b, [0, 0], Some([1_300_000, 0]), &g);
                assert_eq!(
                    check.is_ok(),
                    within,
                    "turned round {round}, {dx} along and {dz} across: {check:?}"
                );
            }
        }
    }

    /// #5067: the lift's checks ([`Load::check_lift`], [`Load::check_sides`]) and the holds ([`assign`]) measure a
    /// carrier's reach to the same place, for every load, lying or standing (a standing frame is lifted along the
    /// line its carriers stand on and laid between them). Each carrier is moved off where it holds the load, to just
    /// inside and just beyond [`GRIP_REACH`]: the checks admit it exactly when its hold, as it is said, is within reach.
    #[test]
    fn the_lifts_checks_and_the_holds_measure_reach_to_the_same_place() {
        use crate::activity::carry::{Carry, GRIP_REACH};
        let (front, back) = (id(1), id(2));
        for (family, kind) in LOADS {
            let e = entry(family, kind);
            let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
            let held = load.held().unwrap();
            // The carry's frame as the plan's: its back toward its front along +x, the load's middle at the origin.
            let plan = |h: &Hold| {
                let p = held.1.rotate(h.middle()).unwrap();
                [held.0.x + p.x, held.0.z + p.z]
            };
            let far = |a: [i64; 2], b: [i64; 2]| {
                (i128::from(a[0] - b[0]).pow(2) + i128::from(a[1] - b[1]).pow(2)).isqrt() as i64
            };
            let ends = [
                load.hold_along(load.grips[1]),
                load.hold_along(load.grips[0]),
            ];
            for d in [0, 350_000, 690_000, 710_000, 1_000_000] {
                // Both ends as far out along the line: the load stays centred between them.
                let (f, b) = ([ends[0] + d, 0], [ends[1] - d, 0]);
                let h = assign(&g, &load, held, front, back, &[]).unwrap();
                let within = far(f, plan(&h[0])) <= GRIP_REACH && far(b, plan(&h[1])) <= GRIP_REACH;
                let check = load.check_lift(load.crew as usize, f, b, [0, 0], None, &g);
                assert_eq!(
                    check.is_ok(),
                    within,
                    "{kind}: its ends {d} µm out: {check:?}"
                );
                assert!(
                    (far(f, plan(&h[0])) - d).abs() <= 2,
                    "{kind}: the front's hold"
                );
            }
            // Its sides, each off the load's edge on the side it stands.
            let (f, b) = ([ends[0] + 350_000, 0], [ends[1] - 350_000, 0]);
            let (f3, b3) = (Vec3::new(f[0], 0, 0), Vec3::new(b[0], 0, 0));
            let edge = load.held_half().unwrap().z;
            for d in [350_000, 690_000, 710_000, 1_000_000] {
                let at: Vec<(Id, [i64; 2])> = load
                    .side_places()
                    .iter()
                    .enumerate()
                    .map(|(k, p)| {
                        let z = (edge + d) * p[1].signum();
                        (id(3 + k as u64), [load.hold_along(p[0]), z])
                    })
                    .collect();
                if at.is_empty() {
                    continue;
                }
                let places: Vec<(Id, [i64; 2])> = at
                    .iter()
                    .map(|(who, p)| (*who, Carry::place_of(f3, b3, Vec3::new(p[0], 0, p[1]))))
                    .collect();
                let h = assign(&g, &load, held, front, back, &places).unwrap();
                let within = at
                    .iter()
                    .zip(&h[2..])
                    .all(|((_, p), hold)| far(*p, plan(hold)) <= GRIP_REACH);
                let crew = 2 + at.len();
                let check = load.check_sides(crew, f, b, [0, 0], None, &at, &g);
                assert_eq!(
                    check.is_ok(),
                    within,
                    "{kind}: its sides {d} µm off: {check:?}"
                );
                for ((_, p), hold) in at.iter().zip(&h[2..]) {
                    assert!(
                        (far(*p, plan(hold)) - d).abs() <= 2,
                        "{kind}: {}",
                        hold.grip
                    );
                }
            }
        }
    }

    #[test]
    fn wider_holders_keep_their_clearance_without_moving_either_contact() {
        let e = entry("construction", "rack_upright");
        let load = Load::of(&e).unwrap();
        let assigned = assign(
            &grips_of(&e).unwrap(),
            &load,
            (Vec3::ZERO, Quat::IDENTITY),
            id(1),
            id(2),
            &[],
        )
        .unwrap();
        for hold in standing(&assigned, load.half) {
            assert_eq!(stance_for(&hold, Size::Standard), Some(stance(&hold)));
            for size in [Size::Medium, Size::Large] {
                let (at, face) = stance_for(&hold, size).unwrap();
                for h in hold.hands {
                    assert_eq!((face.x, face.z), (h.x, h.z));
                    assert_eq!(at.x.abs() - h.x.abs(), size.radius_mm() * 1000 + 70_000);
                    assert!((at.x - h.x).abs() <= super::super::GRIP_REACH);
                }
            }
            assert!(stance_for(&hold, Size::Giant).is_none());
        }
    }

    /// #5067: a frame taken standing is held at its edge along its carriers' line, so its carriers reach it from
    /// beside its edges (its own x) and not from its faces (its own z), where its extent is its 76 mm thickness.
    #[test]
    fn a_standing_frame_is_within_reach_from_beside_its_edges_not_from_its_faces() {
        use crate::activity::carry::{GRIP_REACH, REACH};
        for (kind, half) in [("rack_upright", 609_500), ("rack_upright_6m", 609_500)] {
            let e = entry("construction", kind);
            let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
            // Along its x: the carry's frame is the frame's own.
            let h = assign(&g, &load, (Vec3::ZERO, Quat::IDENTITY), id(1), id(2), &[]).unwrap();
            assert_eq!(h[0].middle().x, half, "{kind}");
            assert!(half + REACH - h[0].middle().x <= GRIP_REACH, "{kind}");
            // Along its z: the carry's +x is the frame's z, so the frame is held a quarter turn round in its slot.
            let quarter = Quat::from_yaw_mdeg(90_000).unwrap();
            let h = assign(&g, &load, (Vec3::ZERO, quarter), id(1), id(2), &[]).unwrap();
            let along = quarter.rotate(h[0].middle()).unwrap().x;
            assert!((along.abs() - 38_000).abs() <= 2, "{kind}: at its face");
            assert!(2_200_000 - along > GRIP_REACH, "{kind}: 2.2 m off its face");
        }
    }

    #[test]
    fn holds_read_back_as_written() {
        let e = entry("carpentry", "timber_rail");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let sides = [(id(3), [-500_000, 400_000]), (id(4), [500_000, -400_000])];
        let holds = Holds {
            load: id(9),
            phase: SET_IN.into(),
            since: 1_500_000,
            until: Some(3_500_000),
            holds: assign(&g, &load, load.held().unwrap(), id(1), id(2), &sides).unwrap(),
        };
        let v = Value::Map(holds.fields(id(8)).unwrap());
        assert_eq!(Holds::read(&v), Some(holds.clone()));
        assert_eq!(holds.of(id(4)).map(|h| h.grip.as_str()), Some("grip_r"));
    }

    /// #7604: a crew of six whose front and back stand off the load's middle by more than half the pitch between its
    /// middle grips, its four sides each beside its own grip: every side takes that grip, at the lift's check and in
    /// who holds which, whichever way the crew stands off and in either join order. On a rack beam (grips 400 mm
    /// apart, the crew 350 mm off, as in #7580's refused take) and on a timber bundle (1 m apart, 600 mm off), from
    /// their entries' grips alone. A side that stands out of reach of its grip is refused by name, with its grip.
    #[test]
    fn sides_take_their_own_grips_with_the_crew_off_the_middle() {
        use crate::activity::carry::{Carry, GRIP_REACH};
        for (kind, off) in [("rack_beam", 350_000), ("timber_bundle", 600_000)] {
            let e = entry("construction", kind);
            let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
            assert_eq!(load.most(), 6, "{kind}");
            let [b, f] = load.places();
            // Each side beside its own grip ([`Load::side_places`]: the k-th beside the k-th between the ends).
            let beside: Vec<(Id, [i64; 2])> = load
                .side_places()
                .into_iter()
                .enumerate()
                .map(|(k, p)| (id(k as u64 + 3), p))
                .collect();
            let own: Vec<&str> = g[1..g.len() - 1].iter().map(|g| g.name.as_str()).collect();
            for shift in [-off, off] {
                for order in [[0, 1, 2, 3], [3, 1, 0, 2]] {
                    let sides: Vec<(Id, [i64; 2])> = order.iter().map(|k| beside[*k]).collect();
                    let (fr, bk) = ([f + shift, 0], [b + shift, 0]);
                    let check = load.check_sides(
                        6,
                        fr,
                        bk,
                        [0, 0],
                        Some([load.half_length, 0]),
                        &sides,
                        &g,
                    );
                    assert!(check.is_ok(), "{kind} {shift} {order:?}: {check:?}");
                    let (f3, b3) = (Vec3::new(fr[0], 0, 0), Vec3::new(bk[0], 0, 0));
                    let places: Vec<(Id, [i64; 2])> = sides
                        .iter()
                        .map(|(who, p)| (*who, Carry::place_of(f3, b3, Vec3::new(p[0], 0, p[1]))))
                        .collect();
                    let h = assign(&g, &load, load.held().unwrap(), id(1), id(2), &places).unwrap();
                    let want: Vec<&str> = order.iter().map(|k| own[*k]).collect();
                    assert_eq!(names(&h)[2..], want[..], "{kind} {shift} {order:?}");
                }
            }
            // Out of reach of its grip, a side is refused by name, with the grip it holds.
            let mut far = beside.clone();
            far[3].1[1] += far[3].1[1].signum() * GRIP_REACH;
            let r = load
                .check_sides(
                    6,
                    [f - off, 0],
                    [b - off, 0],
                    [0, 0],
                    Some([load.half_length, 0]),
                    &far,
                    &g,
                )
                .unwrap_err();
            assert_eq!(r.name, "carry-grip-out-of-reach", "{kind}");
            assert!(
                r.detail.contains(&replica::world_model::show(id(6))) && r.detail.contains(own[3]),
                "{kind}: {}",
                r.detail
            );
        }
    }

    /// #7604's second read: a rack beam's crew of five, its three sides at -0.25, 0.05 and 0.1 m along it. Paired for
    /// the least sum, the last would hold the grip at 0.65 m, 0.55 m along and 0.73 m from its edge, past its reach;
    /// paired so the farthest is least far (grips at -0.65, -0.25 and 0.25 m: 0.4 m along at most), every side reaches
    /// its grip, and the lift's check admits the crew.
    #[test]
    fn no_side_is_paired_farther_than_another_order_would_pair_it() {
        let e = entry("construction", "rack_beam");
        let (load, g) = (Load::of(&e).unwrap(), grips_of(&e).unwrap());
        let [b, f] = load.places();
        let off = load.half_width + crate::activity::carry::SIDE_REACH;
        let sides = [
            (id(3), [-250_000, off]),
            (id(4), [50_000, -off]),
            (id(5), [100_000, off]),
        ];
        let check = load.check_sides(
            5,
            [f, 0],
            [b, 0],
            [0, 0],
            Some([load.half_length, 0]),
            &sides,
            &g,
        );
        assert!(check.is_ok(), "{check:?}");
    }

    /// #9096: one reading of who holds a part. Live holds on it name its holders, first in a crew's order; released,
    /// or on another load, nobody; no holds said, nobody named and the crew's order as it joined.
    #[test]
    fn i9096_holders_are_read_one_way() {
        let (part, other) = (id(1), id(2));
        let (helper, a, b) = (id(10), id(11), id(12));
        let holds = |load: Id, phase: &str| Holds {
            load,
            phase: phase.to_owned(),
            since: 0,
            until: None,
            holds: [a, b]
                .into_iter()
                .map(|body| Hold {
                    body,
                    grip: "foot".to_owned(),
                    at: Vec3::ZERO,
                    hands: [Vec3::ZERO, Vec3::new(0, 300_000, 0)],
                })
                .collect(),
        };
        let held = holds(part, HELD);
        let joined = [helper, a, b];
        assert_eq!(
            holders_of(Some(&held), part),
            Some([a, b].into_iter().collect())
        );
        assert_eq!(
            holders_first(&joined, Some(&held), part),
            vec![a, b, helper],
            "the helper joined first, the holders lead"
        );
        for h in [holds(part, RELEASED), holds(other, HELD)] {
            assert_eq!(
                holders_of(Some(&h), part),
                Some(Default::default()),
                "{}",
                h.phase
            );
            assert_eq!(holders_first(&joined, Some(&h), part), joined.to_vec());
        }
        // R107: the holders in their holds' order, whatever order they joined in: an end keeps its grip.
        let mut swapped = holds(part, HELD);
        swapped.holds.reverse();
        assert_eq!(
            holders_first(&joined, Some(&swapped), part),
            vec![b, a, helper]
        );
        assert_eq!(holders_of(None, part), None, "no holds said");
        assert_eq!(holders_first(&joined, None, part), joined.to_vec());
    }
}
