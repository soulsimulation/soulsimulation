//! The way of a part into its place: how far a hand reaches along it, and how it is stepped in and out.

use super::*;

/// Whether hold `h`'s two hands are its grip's authored pair (`hand_offsets_mm`, #7755). Only an authored pair is
/// judged hand by hand ([`Carrier::hands`]); default contacts, 0.1 m either side along the load, are judged at their
/// middle, as the load's own places are made (`Load::reach`, `Load::hold_along`), so a crew at them is not refused.
pub fn authored_hands(grips: &[Grip], h: &grips::Hold) -> bool {
    let Some([a, b]) = grips
        .iter()
        .find(|g| g.name == h.grip)
        .and_then(|g| g.hand_offsets)
    else {
        return false;
    };
    let [p, q] = h.hands;
    let (d, o) = (
        [q.x - p.x, q.y - p.y, q.z - p.z],
        [b.x - a.x, b.y - a.y, b.z - a.z],
    );
    d == o || d == o.map(|v| -v)
}

/// How far below its feet a member reaches a hold, µm (#5434): one standing on a level above the load (a deck, a
/// loft) bends to it this far and no farther.
pub const HOLD_BELOW: i64 = 500_000;

/// The reach of a member whose standing reach is `reach` (#5434): its own while it stands on a floor; none at all
/// (every hold is out of reach, [`out_of_reach`]) while it does not: seated, lying, on a ladder or a stair's run.
pub fn reach_standing(stands: bool, reach: i64) -> i64 {
    if stands { reach } else { i64::MIN }
}

/// `part.grip-out-of-reach`, naming the first of `carriers` that would not reach where it holds the part with the crew's
/// node at `node` (on the crew's ground, µm): more than its reach from it on the plan ([`Carrier::plan_reach`]), or it more than the
/// carrier's standing reach above its feet, or (#5434) [`HOLD_BELOW`] or more below them. A carrier's feet are given
/// in the crew's ground's frame, height included, whatever level it stands on.
pub fn out_of_reach(carriers: &[Carrier], node: (Vec3, Quat)) -> R<()> {
    for c in carriers {
        for grip in c.hands.unwrap_or([c.grip; 2]) {
            let (squared, up, beyond) = stretch(c, grip, node)?;
            if !beyond {
                continue;
            }
            let off = squared.isqrt();
            if c.reach == i64::MIN {
                return Err(refusal(
                    "part.grip-out-of-reach",
                    format!(
                        "{} does not stand on a floor (seated, lying or on a ladder), so it reaches no hold; next: \
                         stand first",
                        show(c.body)
                    ),
                ));
            }
            if up <= -HOLD_BELOW {
                return Err(refusal(
                    "part.grip-out-of-reach",
                    format!(
                        "{} would stand {} mm from its grip, {} mm above it; a hold is less than {} mm below the feet",
                        show(c.body),
                        off / 1000,
                        -up / 1000,
                        HOLD_BELOW / 1000
                    ),
                ));
            }
            return Err(refusal(
                "part.grip-out-of-reach",
                format!(
                    "{} would stand {} mm from its grip, {} mm below it; at most {} mm and {} mm",
                    show(c.body),
                    off / 1000,
                    up / 1000,
                    c.plan_reach() / 1000,
                    c.reach / 1000
                ),
            ));
        }
    }
    Ok(())
}

/// How far `c`'s hand at `grip` is from its feet with the crew's node at `node`: on the plan (squared, µm) and up, and
/// whether that is out of its reach, by the rule of [`out_of_reach`].
fn stretch(c: &Carrier, grip: Vec3, node: (Vec3, Quat)) -> R<(i128, i64, bool)> {
    let g = node
        .1
        .rotate(grip)
        .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
    let at = Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z);
    let (dx, dz) = (i128::from(at.x - c.feet.x), i128::from(at.z - c.feet.z));
    let squared = dx * dx + dz * dz;
    let up = at.y - c.feet.y;
    // Each hand of an authored pair to the last µm; the one hold of the others to the whole µm.
    let least = match c.hands {
        Some(_) => i128::from(c.plan_reach()).pow(2) + 1,
        None => i128::from(c.plan_reach() + 1).pow(2),
    };
    let beyond = c.reach == i64::MIN || up <= -HOLD_BELOW || squared >= least || up > c.reach;
    Ok((squared, up, beyond))
}

/// Whether `c` reaches its hold with the crew's node at `node`: [`out_of_reach`], with nothing said of why not.
pub(crate) fn reaches(c: &Carrier, node: (Vec3, Quat)) -> bool {
    let hands = c.hands.unwrap_or([c.grip; 2]);
    let other = c.hands.is_some();
    let near = |grip| stretch(c, grip, node).is_ok_and(|s| !s.2);
    near(hands[0]) && (!other || near(hands[1]))
}

/// A carrier's walk beside its crew's part on a set-in track or its way back (#5067): its body, where it stands when
/// the track starts and when it ends, on the crew's ground (µm), and its pace, µm a second. The world carries its
/// body along that straight line (`sim::controller::Track`), never a jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walk {
    pub body: Id,
    pub from: Vec3,
    pub to: Vec3,
    pub speed: i64,
}

/// #7794: a part on its way with its crew walking beside it, held where it is ([`Assembly::paused_pass`]).
pub(crate) struct PausedPass {
    pub part: Id,
    pub ground: Id,
    pub by: Id,
    pub walks: [Walk; 2],
}

/// #9142: a part held on its way for a body in its own way or in a carrier's ([`Assembly::held_up`]): where its crew's
/// node is on the ground, and the walks of those who carry it.
pub(crate) struct HeldUp {
    pub part: Id,
    pub ground: Id,
    pub by: Id,
    pub node: (Vec3, Quat),
    pub walks: Vec<Walk>,
}

impl Walk {
    /// The same walk the other way, in `span` µs: the way back of a seating refused.
    pub fn back(&self, span: Micros) -> Walk {
        Walk {
            body: self.body,
            from: self.to,
            to: self.from,
            speed: pace(self.from, self.to, span),
        }
    }
}

/// The pace, µm a second, that takes a body from `a` to `b` on the plan [`WALK_EARLY`] before `span` µs are over.
pub(crate) fn pace(a: Vec3, b: Vec3, span: Micros) -> i64 {
    let far = (i128::from(b.x - a.x).pow(2) + i128::from(b.z - a.z).pow(2)).isqrt();
    let time = i128::from((span - WALK_EARLY).max(WALK_EARLY));
    // Rounded up: never a step late.
    i64::try_from((far * 1_000_000 + time - 1) / time)
        .unwrap_or(i64::MAX)
        .max(1)
}

/// Who stands and who walks on a set-in track from `from` to `to` (the crew's node's position at each end, its turn
/// `turn` all the way), of `carriers`, the crew's `ends` its front and its back (#5067, see the module's notes).
/// `walkable(body, a, b)`: whether `body` may walk the straight way from `a` to `b` on its ground now. Each walk from
/// where the carrier stands to the same place from the part at the track's end; its pace is set by the track's time
/// ([`Walk::back`], [`Assembly::put`]). `part.grip-out-of-reach`, naming the carrier, when one is out of reach where
/// the track starts, or could neither stand within reach to its end nor walk beside the part.
pub fn ways(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: Vec3,
    to: Vec3,
    turn: Quat,
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> R<Vec<Walk>> {
    ways_turning(carriers, ends, from, to, (turn, turn), walkable)
}

/// [`ways`] for a set-in whose node turns from `turns.0` where it starts to `turns.1` where it ends (#5067: the part
/// seated turned as its slot is): each carrier's reach at the end is judged with the end's turn.
pub fn ways_turning(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: Vec3,
    to: Vec3,
    (turn, end_turn): (Quat, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> R<Vec<Walk>> {
    out_of_reach(carriers, (from, turn))?;
    let (held_turn, turn) = (turn, end_turn);
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    if far <= i128::from(WALK_LEAST) {
        // A set-in this short walks nobody beside the part; one a few centimetres out of reach where it ends steps toward
        // its hold, as on a longer track (#5528, [`step_in`]): a set-down where its crew stands moves the part off its
        // carriers by as much as that (#7233: a free set-down left a carrier 711 mm from its hold where it ended).
        let mut walks = Vec::new();
        for c in carriers {
            let Err(r) = out_of_reach(&[*c], (to, turn)) else {
                continue;
            };
            match step_in(c, (to, turn)).filter(|p| walkable(c.body, c.feet, *p)) {
                Some(p) => walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                }),
                None => return Err(r),
            }
        }
        return Ok(walks);
    }
    let mut walks = Vec::new();
    for c in carriers {
        let beside = Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        let stands = out_of_reach(&[*c], (to, turn));
        let walks_it = match (ends.contains(&c.body), &stands) {
            // The front and the back stand when they can.
            (true, Ok(())) => false,
            // #7755: one whose hold's middle is in reach where the track ends but not one hand steps toward that hand
            // (below, #5528), as it would stand, rather than walk the track beside the part.
            (true, Err(_))
                if out_of_reach(&[Carrier { hands: None, ..*c }], (to, turn)).is_ok()
                    && step_in(c, (to, turn)).is_some_and(|p| walkable(c.body, c.feet, p)) =>
            {
                false
            }
            // One walks beside the part only where it reaches its hold from there (#9131): a walk beside a part that
            // ends above its walker's reach is no way of holding it. One that does not is judged as one who stands.
            // Where the set-in itself tilts the part (stood on its end, say), only its rise is asked, with the turn it
            // is held at: what the tilt adds to one end's height is not judged here, as before.
            _ => {
                let there = Carrier { feet: beside, ..*c };
                let reaches = |q| out_of_reach(&[there], (to, q)).is_ok();
                walkable(c.body, c.feet, beside)
                    && (reaches(turn) || tilted(c.grip, held_turn, turn)? && reaches(held_turn))
            }
        };
        if walks_it {
            walks.push(Walk {
                body: c.body,
                from: c.feet,
                to: beside,
                speed: 0,
            });
        } else if let Err(r) = stands {
            // #5528: one a few centimetres out of reach where the track ends (its walk ended that far off its mark)
            // steps toward its hold, there, until it is [`STEP_MARGIN`] inside its reach, over ground it can walk.
            if let Some(p) = step_in(c, (to, turn))
                && walkable(c.body, c.feet, p)
            {
                walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                });
                continue;
            }
            // #7181: its place beside the part where the track ends is no ground it can walk (a body's room from a
            // post beside the place the part goes, say): it walks instead to the nearest place beyond it on its own
            // line from its hold, still within reach at every tick.
            if let Some(p) = step_beyond(c, (to, turn), beside, &|p| walkable(c.body, c.feet, p)) {
                walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                });
                continue;
            }
            return Err(refusal(
                r.name,
                format!(
                    "{}; and the way beside the part, to ({}, {}) mm, is not ground it can walk",
                    r.detail,
                    beside.x / 1000,
                    beside.z / 1000
                ),
            ));
        }
    }
    Ok(walks)
}

/// Who of `carriers` a part goes into on its way through `track`, its node's poses ([`Feed::into`]): one who stands still
/// for it. Those in `walkers` go with it.
pub(super) fn goes_into<T>(
    carriers: &[Carrier],
    walkers: &[Id],
    track: &[(Vec3, Quat)],
    feed: &Feed<T>,
) -> Option<Id> {
    let into = |c: &&Carrier| track.windows(2).any(|leg| (feed.into)(c, leg[0], leg[1]));
    let mut stand = carriers.iter().filter(|c| !walkers.contains(&c.body));
    stand.find(into).map(|c| c.body)
}

/// Whether turning the node from `a` to `b` moves hold `grip` (the node's frame) up or down by more than
/// [`WALK_LEAST`]: the set-in tilts the part, it does not only bring it to another height.
pub(super) fn tilted(grip: Vec3, a: Quat, b: Quat) -> R<bool> {
    let up = |q: Quat| {
        let g = q
            .rotate(grip)
            .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
        Ok(g.y)
    };
    Ok((up(b)? - up(a)?).abs() > WALK_LEAST)
}

/// The farthest a carrier steps toward its hold where a set-in ends, µm (#5528): a crew walk ends within 0.3 m of its
/// goal; one farther off is refused as before.
const STEP_IN: i64 = 300_000;

/// How far inside its reach a carrier stepping toward its hold stops, µm (#5528): its step is no longer than it
/// needs; the world carries it there exactly.
pub(super) const STEP_MARGIN: i64 = 10_000;

/// Where carrier `c`, out of reach of its hold with the crew's node at `node`, stands [`STEP_MARGIN`] inside its reach
/// on the straight way from its feet toward the hold on the plan (#5528); none when that is more than [`STEP_IN`] away
/// or the hold is above its standing reach. The hold is its hand contact farthest from its feet (#7755: both reach).
fn step_in(c: &Carrier, node: (Vec3, Quat)) -> Option<Vec3> {
    let off = |a: &Vec3| i128::from(c.feet.x - a.x).pow(2) + i128::from(c.feet.z - a.z).pow(2);
    let at = c
        .hands
        .unwrap_or([c.grip; 2])
        .into_iter()
        .map(|h| {
            let g = node.1.rotate(h).ok()?;
            Some(Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max_by_key(off)?;
    if at.y - c.feet.y > c.reach {
        return None;
    }
    let (dx, dz) = (c.feet.x - at.x, c.feet.z - at.z);
    let off = i64::try_from((i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt()).ok()?;
    let want = c.plan_reach() - STEP_MARGIN;
    if off <= want || off - want > STEP_IN {
        return None;
    }
    let p = Vec3::new(at.x + dx * want / off, c.feet.y, at.z + dz * want / off);
    out_of_reach(&[Carrier { feet: p, ..*c }], node)
        .is_ok()
        .then_some(p)
}

/// How far a part's hold moves on a set-in while a carrier who walks beside it has arrived and stands, µm: the track's
/// pace over [`WALK_EARLY`] (#7181).
const STEP_LEAD: i64 = SET_IN_PACE * WALK_EARLY / 1_000_000;

/// Where carrier `c` walks on a set-in when its place `beside` the part where the track ends (its place from the part
/// kept, the crew's node at `node`) is no ground it may walk to (#7181): the first point beyond `beside` on the line
/// from its hold through it, every [`STEP_OUT_BY`] up to [`STEP_IN`] farther, that it may walk to straight from its
/// feet (`walked`) and from which it still reaches its hold ([`STEP_MARGIN`] and [`STEP_LEAD`] inside its reach). The
/// line from its hold is the line it already stands on from the part (an end carrier's along the part, a side
/// carrier's across it), so it keeps its hold and its side, and stands only farther from what it may not walk on.
/// None when there is no such point, or its hold is above its standing reach.
///
/// In reach at every tick of the set-in: it starts in reach (the put checks every carrier where the track starts),
/// its walk and its hold's track are both straight, so how far apart they are is largest at an end of the walk; it
/// arrives [`WALK_EARLY`] before the track ends, and its hold comes at most [`STEP_LEAD`] nearer in that time, which
/// its place keeps in hand.
pub(crate) fn step_beyond(
    c: &Carrier,
    node: (Vec3, Quat),
    beside: Vec3,
    walked: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let g = node.1.rotate(c.grip).ok()?;
    let at = Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z);
    if at.y - beside.y > c.reach {
        return None;
    }
    let (dx, dz) = (
        i128::from(beside.x) - i128::from(at.x),
        i128::from(beside.z) - i128::from(at.z),
    );
    let off = (dx * dx + dz * dz).isqrt();
    if off == 0 {
        return None;
    }
    let most = i128::from(c.plan_reach() - STEP_MARGIN - STEP_LEAD).min(off + i128::from(STEP_IN));
    let mut r = off + i128::from(STEP_OUT_BY);
    while r <= most {
        let p = Vec3::new(
            at.x + i64::try_from(dx * r / off).ok()?,
            beside.y,
            at.z + i64::try_from(dz * r / off).ok()?,
        );
        if out_of_reach(&[Carrier { feet: p, ..*c }], node).is_ok() && walked(p) {
            return Some(p);
        }
        r += i128::from(STEP_OUT_BY);
    }
    None
}

/// Where an unseat's end standing at `feet` stands squared onto its part's line (#7310), on the plan at its height:
/// on the part's long `axis` through its `middle`, on its hold's (`hold`) side, as far from the middle as it stands, but
/// never nearer than its own place (its hold put on that line, pushed out by the load's reach of that end, `reach`:
/// the load's [`Load::reach`], the back's for the axis' minus side, the front's for its plus side). A walk to its place
/// ends some centimetres off it, and where the place is no ground (a rack beam's, by an upright) beyond it.
pub(crate) fn end_place(
    hold: Vec3,
    middle: Vec3,
    axis: [i64; 2],
    reach: [i64; 2],
    feet: Vec3,
) -> Option<Vec3> {
    let n = (i128::from(axis[0]).pow(2) + i128::from(axis[1]).pow(2)).isqrt();
    if n == 0 {
        return None;
    }
    let along = |p: Vec3| {
        (i128::from(p.x - middle.x) * i128::from(axis[0])
            + i128::from(p.z - middle.z) * i128::from(axis[1]))
            / n
    };
    let (h, stands) = (along(hold), along(feet));
    let out = match h < 0 {
        true => (h - i128::from(reach[0])).min(stands),
        false => (h + i128::from(reach[1])).max(stands),
    };
    let at = |m: i64, a: i64| m + i64::try_from(out * i128::from(a) / n).unwrap_or(0);
    Some(Vec3::new(
        at(middle.x, axis[0]),
        feet.y,
        at(middle.z, axis[1]),
    ))
}

/// Where an unseat's end carrier `c` stands to take its part out (#7310), the crew's node holding the part at `node`:
/// none when it may stay where it stands. An end off its own `place` on the part's line (a walk to it ends within
/// some centimetres) walks to it when the way there is `ground`: the crew holds the part along its carriers' line,
/// and ends standing crooked would turn the part as it is carried, deeper into what it was seated between. Then, its
/// way `across` the part's line not ground (each way from its place as far as `across` says, the part's half width and
/// a side carrier's reach beside it: where its crew's sides stand to carry it, the way the crew turns or sidesteps
/// out), the first point beyond its place on its line from its hold whose way across is ground and from which it
/// reaches its hold ([`step_beyond`], as a set-in's end is stepped where it ends, #7181), its straight way there
/// `ground` too: an end gripped at its place between what stands at the part's ends (posts, uprights) is walked out
/// past their room as the part comes out, so the crew leaves square. With no such point in reach it stays at its
/// place, as before.
pub(crate) fn unseat_place(
    c: &Carrier,
    node: (Vec3, Quat),
    place: Option<Vec3>,
    across: [i64; 2],
    ground: &dyn Fn(Vec3, Vec3) -> bool,
) -> Option<Vec3> {
    let clear = |p: Vec3| {
        [1, -1]
            .into_iter()
            .all(|s| ground(p, Vec3::new(p.x + s * across[0], p.y, p.z + s * across[1])))
    };
    let near = |p: &Vec3| on_plan(c.feet, *p) <= i128::from(STEP_IN);
    let reaches = |p: &Vec3| out_of_reach(&[Carrier { feet: *p, ..*c }], node).is_ok();
    let base = place
        .filter(|p| *p != c.feet && near(p) && reaches(p) && ground(c.feet, *p))
        .unwrap_or(c.feet);
    let moved = (base != c.feet).then_some(base);
    if clear(base) {
        return moved;
    }
    let at = Carrier { feet: base, ..*c };
    step_beyond(&at, node, base, &|p| ground(c.feet, p) && clear(p)).or(moved)
}

/// Where an unseat's two ends (`old`: front, back) take their part from (#7310): where `walks` (some of the ends', from
/// [`Assembly::unseat_steps`]) take them, when neither end is `busy` (already carried on a track, mid-walk: a second
/// track would replace it) and the take is `admitted` from there; else where they stand, with no walk. An unseat the
/// world takes from where its ends stand is never refused for where they would go.
pub(crate) fn unseat_ends(
    old: [(Id, Vec3); 2],
    walks: Vec<Walk>,
    busy: bool,
    admitted: &mut dyn FnMut([Vec3; 2]) -> bool,
) -> ([Vec3; 2], Vec<Walk>) {
    let at = |(b, p): (Id, Vec3)| walks.iter().find(|w| w.body == b).map_or(p, |w| w.to);
    let new = [at(old[0]), at(old[1])];
    match busy || walks.is_empty() || !admitted(new) {
        true => ([old[0].1, old[1].1], Vec::new()),
        false => (new, walks),
    }
}

/// The farthest beyond its base point a carrier is stepped to be clear of the ground its crew's part will cut, µm
/// (#5612): the world moves a body to a place its Soul did not name no farther than this.
pub(crate) const STEP_OUT: i64 = 100_000;

/// How far apart the points [`clear_out`] tries are, µm.
const STEP_OUT_BY: i64 = 10_000;

/// The turns from a base's own line out of a cut that [`clear_out`] tries next, as cosine and sine in millionths: 15°
/// to 90° each way (#7187). A carrier beside the end of a long, thin part stands almost on the part's long line from
/// its middle, so that line runs along the part's side, not away from it: a body 0.34 m beside a bent's post was still
/// inside its cut 100 mm out along it, while 80 mm out along it turned 15° away from the bent is clear.
pub(super) const TURNS: [(i128, i128); 6] = [
    (965_926, 258_819),
    (866_025, 500_000),
    (707_107, 707_107),
    (500_000, 866_025),
    (258_819, 965_926),
    (0, 1_000_000),
];

/// The first point clear of the ground a crew's part will cut for a carrier whose own places are inside it (#5612):
/// for each of `bases` in order (its place in the crew, else where it would stand) that is itself `inside` the cut,
/// every [`STEP_OUT_BY`] out from it along the plan's line from the crew's `middle` through it, at most [`STEP_OUT`]
/// beyond it; when no base has such a point on its own line, the same along that line turned each way by each of
/// [`TURNS`] in turn (#7187). A point is taken when it is not `inside`, the carrier `reaches` its hold from it (asked
/// only when there is a hold to reach) and it may be `walked` to. The base itself is never taken: it is what the
/// caller tried first. A base on the middle has no line out. None when there is no such point: nothing is moved here.
pub(crate) fn clear_out(
    middle: Vec3,
    bases: &[Vec3],
    inside: &dyn Fn(Vec3) -> R<bool>,
    reaches: Option<&dyn Fn(Vec3) -> bool>,
    walked: &dyn Fn(Vec3) -> R<bool>,
) -> R<Option<Vec3>> {
    let mut lines = Vec::new();
    for base in bases {
        let (dx, dz) = (
            i128::from(base.x) - i128::from(middle.x),
            i128::from(base.z) - i128::from(middle.z),
        );
        if dx == 0 && dz == 0 || !inside(*base)? {
            continue;
        }
        lines.push((*base, dx, dz));
    }
    let turned = TURNS.iter().flat_map(|&(c, s)| [(c, s), (c, -s)]);
    for (c, s) in [(1_000_000, 0)].into_iter().chain(turned) {
        for &(base, dx, dz) in &lines {
            let (tx, tz) = ((dx * c - dz * s) / 1_000_000, (dx * s + dz * c) / 1_000_000);
            let len = (tx * tx + tz * tz).isqrt();
            if len == 0 {
                continue;
            }
            for k in 1..=STEP_OUT / STEP_OUT_BY {
                // Rounded toward the base: never beyond the cap.
                let out = |d: i128| (d * i128::from(k * STEP_OUT_BY) / len) as i64;
                let p = Vec3::new(base.x + out(tx), base.y, base.z + out(tz));
                if !inside(p)? && reaches.is_none_or(|r| r(p)) && walked(p)? {
                    return Ok(Some(p));
                }
            }
        }
    }
    Ok(None)
}

/// How far along its own line [`retake_point`] looks from a carrier's base, either way, µm.
const RETAKE_MOST: i64 = 1_000_000;

/// #7579: where a carrier whose place where its part goes will not do (inside its own class's cut of the part there
/// with no step within the cap, or ground it cannot walk to or a place out of its reach) could stand instead, for a
/// take again. Points on its own line from the crew's `middle` through `base` (its place, else where it would stand),
/// nearest first, either way, up to [`RETAKE_MOST`]: a take keeps each carrier where it stood from the part, and a part
/// taken lying and put standing keeps only that line's share of where it stood (#7566's panel). A point is taken when
/// it is not `inside` the cut, the carrier `reaches` its hold from it, and it is `walkable` from where it stands; then
/// [`sim::orders::ARRIVED`] further out when that is too, so a walk that ends that short of it still ends clear. None
/// when there is no such point.
pub(super) fn retake_point(
    middle: Vec3,
    base: Vec3,
    inside: &dyn Fn(Vec3) -> R<bool>,
    reaches: &dyn Fn(Vec3) -> bool,
    walkable: &dyn Fn(Vec3) -> bool,
) -> R<Option<Vec3>> {
    let (dx, dz) = (
        i128::from(base.x) - i128::from(middle.x),
        i128::from(base.z) - i128::from(middle.z),
    );
    let len = (dx * dx + dz * dz).isqrt();
    if len == 0 {
        return Ok(None);
    }
    let at = |d: i64| {
        let out = |v: i128| (v * i128::from(d) / len) as i64;
        Vec3::new(base.x + out(dx), base.y, base.z + out(dz))
    };
    let fits = |p: Vec3| -> R<bool> { Ok(!inside(p)? && reaches(p) && walkable(p)) };
    for k in 0..=RETAKE_MOST / STEP_OUT_BY {
        for d in [k * STEP_OUT_BY, -k * STEP_OUT_BY] {
            if !fits(at(d))? {
                continue;
            }
            let more = at(d + d.signum() * sim::orders::ARRIVED);
            return Ok(Some(if d != 0 && fits(more)? { more } else { at(d) }));
        }
    }
    Ok(None)
}

/// #7579: what a crew whose put is refused for its own carriers does next, never the same put again. `stuck`: each
/// such carrier, its body, the point where it could stand for a take again where the part is now ([`retake_point`],
/// carried back from where the part would go), else the largest smaller class that would fit, or none. Set down
/// (straight down), each walks to its point (`walk to x,z`, metres) and the crew takes the part again: a take keeps
/// each where it stood from the part, and so does the same put after it. Kept short: a refusal's detail is cut at
/// [`replica::intents::DETAIL_MOST`] bytes. A carrier no point fits names the class that would; where none would, the
/// part goes to another place.
pub(super) fn retake_words(
    activity: Id,
    part: Id,
    again: &str,
    stuck: &[(Id, Result<Vec3, Option<replica::kinds::sizes::Size>>)],
) -> String {
    let crew = show(activity);
    let mut walks = Vec::new();
    for (body, way) in stuck {
        match way {
            Ok(p) => walks.push(format!(
                "{} walk to {},{}",
                show(*body),
                metres(p.x),
                metres(p.z)
            )),
            Err(Some(class)) => {
                return format!(
                    "next: carry set-down {crew}; {} cannot stand clear of it there: a {} body would, in its place",
                    show(*body),
                    class.name()
                );
            }
            Err(None) => {
                return format!(
                    "next: carry {crew} to another place, then part put there: no body of any class can stand clear \
                     of it at {again}"
                );
            }
        }
    }
    format!(
        "next: carry set-down {crew}, then {}, then part take {crew} {}, then the same put",
        walks.join(", "),
        show(part)
    )
}

/// What is round a crew whose put tries a point of [`clear_out`] (#5612), read only then.
pub struct Around<'a> {
    /// An admitted pass needs exact footing everywhere it could stop.
    pub level: &'a dyn Fn(&Walk) -> bool,
    /// A body as the world's controller has it: whether it lies, and its build; none when it has no such body.
    pub body: &'a dyn Fn(Id) -> Option<(bool, replica::kinds::sizes::Build)>,
    /// Whether a body of the given radius (mm, its size class's) may go straight from one point to the other, on the
    /// crew's ground, through no box at a body's height ([`walk_clear`] of the ground's fixed geometry with every part
    /// seated on it, in whatever holds it).
    pub clear: &'a dyn Fn(&Tree, Vec3, Vec3, i64) -> bool,
    /// #8844: a slot's point as its thing's entry gives it (`edit_places::point_of`), for a body seated in a place its
    /// thing lists no point for; [`sim::setdown::body_on`] reads it.
    pub points: &'a dyn Fn(&Tree, Id, u64) -> Option<sim::setdown::Given>,
}

/// The radius of `body`'s size class, mm, as the world's controller has its build (#7230): a step is judged by the
/// carrier's own class, as the walkers' map cuts round it; standard for a body it has no build for.
pub(super) fn radius_of(around: &Around, body: Id) -> i64 {
    (around.body)(body)
        .map_or(replica::kinds::sizes::Size::Standard, |(_, b)| b.size)
        .radius_mm()
}

/// The room `body` takes where it stands ([`radius_of`], and to its own head: #8145).
pub(super) fn room_of(around: &Around, body: Id) -> Room {
    (around.body)(body).map_or(sim::ground::HUMAN_RADIUS.into(), |(_, b)| Room::of(&b))
}

/// How far apart the points of a walk to a new point are asked of the ground, µm (#5612): what the ground leaves out
/// between two of them would be a sliver this wide.
pub(super) const GROUND_STEP: i64 = 5_000;

/// How far apart the points of a walk [`walk_clear`] reads are, µm.
pub(super) const BOX_STEP: i64 = 25_000;

/// How far apart two points are on the plan, µm.
pub(super) fn on_plan(a: Vec3, b: Vec3) -> i128 {
    let d = |p: i64, q: i64| (i128::from(p) - i128::from(q)).pow(2);
    (d(a.x, b.x) + d(a.z, b.z)).isqrt()
}

/// The points a crew stood at, its part turned as it is seated, when the part could not go in from there, for one part
/// and place and with those apart where they stood then (#9142). A search judges a point as if the crew stood on it to
/// the hair. One it named and that was no good once they came is not named again, or they would stand there for ever.
#[derive(Debug, Default)]
pub(super) struct NotFrom {
    pub(super) of: Option<(Id, (Id, Option<u64>))>,
    pub(super) apart: Vec<(Id, Vec3)>,
    pub(super) at: Vec<Vec3>,
}

impl NotFrom {
    /// Refused from `here` as well: every point so far.
    pub(super) fn add(
        &mut self,
        of: (Id, (Id, Option<u64>)),
        apart: &[crate::held_way::Stands],
        here: Vec3,
    ) -> Vec<Vec3> {
        let apart: Vec<_> = apart.iter().map(|a| (a.body, a.feet)).collect();
        if self.of != Some(of) || self.apart != apart {
            *self = Self {
                of: Some(of),
                apart,
                at: Vec::new(),
            };
        }
        if !Self::has(&self.at, here) {
            self.at.push(here);
        }
        self.at.clone()
    }

    /// Whether a walk to `p` ends at one of `at`.
    pub(super) fn has(at: &[Vec3], p: Vec3) -> bool {
        let near = i128::from(skills::route::AT_SPOT);
        at.iter().any(|q| on_plan(*q, p) <= near)
    }
}

/// #9142: a point the part could not go in from is left out until those apart stand elsewhere, or it is another part or
/// place.
#[test]
fn i9142_a_place_it_was_refused_at_is_not_named_again() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, z * 1_000);
    let above = |z| {
        [crate::held_way::Stands {
            body: id(7),
            feet: at(0, z),
            reach: 0,
            more: 0,
            spare: 2,
        }]
    };
    let (one, other) = ((id(1), (id(2), Some(3))), (id(1), (id(2), Some(4))));
    let mut n = NotFrom::default();
    assert_eq!(n.add(one, &above(0), at(1_322, 0)), [at(1_322, 0)]);
    assert_eq!(n.add(one, &above(0), at(1_323, 0)).len(), 1, "the same one");
    let both = n.add(one, &above(0), at(1_072, 250));
    assert!(NotFrom::has(&both, at(1_300, 0)) && NotFrom::has(&both, at(1_072, 250)));
    assert!(!NotFrom::has(&both, at(1_322, 250)));
    assert_eq!(n.add(one, &above(9), at(1_072, 250)), [at(1_072, 250)]);
    assert_eq!(n.add(other, &above(9), at(0, 0)), [at(0, 0)]);
}

/// The points from `a` to `b` in `n` equal steps on the plan, both ends included.
pub(super) fn along(a: Vec3, b: Vec3, step: i64) -> Vec<Vec3> {
    let n = on_plan(a, b) / i128::from(step) + 1;
    let at = |u: i64, v: i64, k: i128| u + ((i128::from(v) - i128::from(u)) * k / n) as i64;
    (0..=n)
        .map(|k| Vec3::new(at(a.x, b.x, k), a.y, at(a.z, b.z, k)))
        .collect()
}
