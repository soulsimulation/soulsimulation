//! What stands in the way of a load, and the words that say so.

use super::*;

/// A carrier of a carry off its place (#5441): its body, how far off (µm: an end, its distance from the other end
/// against the span at the lift or take, as [`Carry::stretched`] reads it; a side, from its place then, as
/// [`Carry::side_apart`]), where it stands and where its place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Off {
    pub who: Id,
    pub over: i64,
    pub at: Vec3,
    pub place: Vec3,
}

/// The carrier of a carry furthest off its place: the end that does not lead (`lead`; the back when none does), or a
/// side; `span` and `placed` the carry's span and its sides' places at the lift or take ([`Carry::sides`]), its ends
/// `(body, where it stands)`, its sides where they stand.
pub(super) fn off_place(
    (span, placed): (i64, &[(Id, [i64; 2])]),
    [(fb, f), (kb, k)]: [(Id, Vec3); 2],
    sides: &BTreeMap<Id, Vec3>,
    lead: Option<Id>,
) -> Off {
    // Each carrier's place in the carry's frame (`[along, across]` from its middle, as `Engine::carry_follows` keeps
    // it), and where its place is now: kept from the leader as `carry_follows` keeps it; with none leading, from the
    // ends' middle.
    let h = [f.x - k.x, f.z - k.z];
    let mut all: Vec<(Id, Vec3, [i64; 2])> = vec![(fb, f, [span / 2, 0]), (kb, k, [-span / 2, 0])];
    all.extend(
        placed
            .iter()
            .filter_map(|(b, was)| Some((*b, *sides.get(b)?, *was))),
    );
    let (from, at0) = match all.iter().find(|c| Some(c.0) == lead) {
        Some(&(_, at, p)) => (p, [at.x, at.z]),
        None => ([0, 0], [(f.x + k.x) / 2, (f.z + k.z) / 2]),
    };
    let place = |p: [i64; 2], y: i64| {
        let o = on_plan([p[0] - from[0], p[1] - from[1]], h);
        Vec3::new(at0[0] + o[0], y, at0[1] + o[1])
    };
    // How far off: an end, its distance from the other against the span ([`Carry::stretched`]); the end named is the
    // one further from its place (the back with none leading). A side, its drift from its place ([`Carry::side_apart`]).
    let ends: Vec<_> = all[..2].iter().filter(|c| Some(c.0) != lead).collect();
    let end = ends
        .iter()
        .max_by_key(|c| (apart(c.1, place(c.2, c.1.y)), c.0 == kb))
        .map(|&&(who, at, p)| Off {
            who,
            over: (apart(f, k) - span).abs(),
            at,
            place: place(p, at.y),
        });
    let side = |&(who, at, was): &(Id, Vec3, [i64; 2])| {
        let now = Carry::place_of(f, k, at);
        let over = apart(Vec3::new(now[0], 0, now[1]), Vec3::new(was[0], 0, was[1]));
        Off {
            who,
            over,
            at,
            place: place(was, at.y),
        }
    };
    let worst = all[2..]
        .iter()
        .filter(|c| Some(c.0) != lead)
        .map(side)
        .max_by_key(|o| o.over);
    match (end, worst) {
        (Some(e), Some(w)) if w.over > e.over => w,
        (Some(e), _) => e,
        (None, Some(w)) => w,
        (None, None) => side(&all[0]),
    }
}

/// The thing on `ground` (not `but`, the carry's own node with its load) whose boxes a carrier at `at` meets on its
/// side toward `place`, within a body's radius and 0.1 m (#5441): what holds it off its place, when it is fixed. Its
/// subtree's boxes count as its own (a frame in a stand is the stand's).
/// How high above a carrier's feet a box is in its way (#5441, [`in_the_way`]), µm: lower than the walkers' band
/// ([`sim::ground::BODY_LOW`], for a load's way), since the walkers' cut holds a body off a frame stand's 0.1 m base (the
/// strangers' back stood still at the stand's face plus a body's radius, tick after tick).
const STEP_OVER: i64 = 50_000;

pub(super) fn in_the_way(
    tree: &Tree,
    ground: Id,
    but: Id,
    at: Vec3,
    place: Vec3,
    others: &[(Id, [i64; 2])],
) -> Option<Id> {
    // A box a body's radius and 0.1 m each side of a point half that ahead of it, toward its place: what it presses on
    // as it is held off (a box beside it counts; one behind it, beyond half its radius, does not).
    let (r, d) = (sim::ground::HUMAN_RADIUS * 1000 + 100_000, apart(at, place));
    if d == 0 {
        return None;
    }
    let (x, z) = (
        at.x + (place.x - at.x) * r / (2 * d),
        at.z + (place.z - at.z) * r / (2 * d),
    );
    let probe = [
        [x - r, z - r],
        [x + r, z - r],
        [x + r, z + r],
        [x - r, z + r],
    ];
    let thing = || {
        let gh = tree.handle(ground)?;
        tree.children(gh)?.iter().find_map(|h| {
            let id = tree.node(*h)?.id();
            let solids = sim::ground::scene::solids_under(tree, *h, gh).ok()?;
            let heights = solids.iter().map(|s| [s.y0 - at.y, s.y1 - at.y]).collect();
            let g = Fixed::with_heights(solids.iter().map(|s| s.ring).collect(), heights);
            let band = [STEP_OVER, sim::ground::BODY_HIGH * 1000];
            (id != but && g.hit_but(&probe, band, &[]).is_some()).then_some(id)
        })
    };
    thing()
        // #8998: else a body there, the nearest, as the public is told of it ([`Engine::others_on`]).
        .or_else(|| {
            others
                .iter()
                .filter(|o| quad_distance(&probe, o.1) < sim::ground::HUMAN_RADIUS * 1000)
                .min_by_key(|o| plan_len([o.1[0] - at.x, o.1[1] - at.z]))
                .map(|o| o.0)
        })
}

/// Whether `e` says a word to one member alone (#9552): its actor is that member or the world, never another.
pub(super) fn said_to_one(e: &Effect) -> bool {
    let to_one = replica::activity::to_one;
    let mut said = e.events.iter().flatten();
    said.any(|v| to_one(v.name.as_str(), &v.fields).is_some())
}

/// `id`, or the outermost container of a kind in `closed` it is in (#8998, the hiding rule: a body in a closed container
/// is never named, the container is).
pub(crate) fn shown_as(tree: &Tree, closed: Option<&BTreeSet<String>>, id: Id) -> Id {
    let node = |n: Id| {
        let n = tree.node(tree.handle(n)?)?;
        Some((plain(n.kind().as_str()).to_owned(), n.parent()))
    };
    shown_by(&node, closed, id)
}

/// [`shown_as`] over `node`: a node's plain kind and its parent.
pub(super) fn shown_by(
    node: &dyn Fn(Id) -> Option<(String, Option<Id>)>,
    closed: Option<&BTreeSet<String>>,
    id: Id,
) -> Id {
    let Some(closed) = closed.filter(|k| !k.is_empty()) else {
        return id;
    };
    let (mut out, mut at) = (id, node(id).and_then(|n| n.1));
    let mut seen = BTreeSet::new();
    while let Some(p) = at.filter(|p| seen.insert(*p)) {
        let Some((kind, parent)) = node(p) else { break };
        if closed.contains(&kind) {
            out = p;
        }
        at = parent;
    }
    out
}

/// A carry's two ends on the plan, `(front, back)` µm.
pub(super) type Ends = ([i64; 2], [i64; 2]);

/// What a carry stopped by fixed geometry meets (#5533): the thing on its ground (not the carry itself) whose boxes the
/// load's way from carriers at `from` to `to` meets, as [`sim::activity::carry::way`] checks it, `floor` the carriers'
/// feet; and the leader's points (`lead`, where it stands) a metre, then two, either side of that way or back along it,
/// whose way the load, carried from where it was set down, keeps clear of every box: at most two, nearest first.
pub(super) fn blocked_by(
    tree: &Tree,
    (fixed, seated): (&Fixed, &Seated),
    carry: &Carry,
    (from, to, floor): (Ends, Ends, i64),
    lead: Option<&(Vec3, Vec<[i64; 2]>)>,
    goal: Option<(Ends, bool)>,
) -> (Option<Id>, Vec<[i64; 2]>) {
    use sim::activity::carry::way;
    let but = carry.began_in.clone().unwrap_or_default();
    // #5571: a part seated on the ground, by the thing that holds it (its assembly).
    let part = || {
        seated
            .parts
            .iter()
            .enumerate()
            .find_map(|(k, (_, holder, [y0, y1]))| {
                let g = Fixed::with_heights(
                    vec![seated.fixed.quads[k]],
                    vec![[y0 - floor, y1 - floor]],
                );
                (*holder != carry.activity && way(&g, &carry.load, from, to, &but).is_err())
                    .then_some(*holder)
            })
    };
    let thing = tree.handle(carry.ground).and_then(|gh| {
        tree.children(gh)?.iter().find_map(|h| {
            let id = tree.node(*h)?.id();
            let solids = sim::ground::scene::solids_under(tree, *h, gh).ok()?;
            let heights = solids
                .iter()
                .map(|s| [s.y0 - floor, s.y1 - floor])
                .collect();
            let g = Fixed::with_heights(solids.iter().map(|s| s.ring).collect(), heights);
            (id != carry.activity && way(&g, &carry.load, from, to, &but).is_err()).then_some(id)
        })
    });
    let thing = thing.or_else(part);
    let Some((l, bodies)) = lead else {
        return (thing, Vec::new());
    };
    // The way the load was going (its heading when it did not move).
    let mid = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
    let (m0, m1) = (mid(from), mid(to));
    let mut u = [m1[0] - m0[0], m1[1] - m0[1]];
    if u == [0, 0] {
        u = [from.0[0] - from.1[0], from.0[1] - from.1[1]];
    }
    (
        thing,
        clear_aside(
            fixed,
            (&carry.load, &but),
            from,
            u,
            (*l, bodies, &[]),
            goal,
            (&[], &[]),
        ),
    )
}

/// Where each of crew `activity`'s carriers stands, on the plan of `ground`, its carry's (µm; #9122: each read in
/// that frame).
pub(super) fn crew_at(
    acts: &Activities,
    tree: &Tree,
    c: &Controller,
    ground: Id,
    activity: Id,
) -> Vec<[i64; 2]> {
    acts.members(activity)
        .unwrap_or(&[])
        .iter()
        .filter_map(|m| stands_on(tree, c, ground, m.body).ok())
        .map(|p| [p.x, p.z])
        .collect()
}

/// The leader's points (it stands at `l`) a metre, then two, either side of `u` (a way on the plan) or back along it,
/// whose way the load, its carriers at `from` moved with it, keeps clear of `fixed` but what it began in, as
/// [`sim::activity::carry::way`] checks it, and each of its carriers (standing at `bodies`) walks clear of every box a
/// body meets (#5533): at most two, nearest first. With `to`, where the carriers stand at the goal of the leader's walk
/// and whether the front leads ([`goal_ends`]), only points from which the load's way on to that goal is clear too
/// ([`swing_clear`]); after those aside, the points a metre to three short of the goal or either side of its line
/// (#5571: a point that clears the step but not the way on to a slot leads back to the same refusal). With none such,
/// the points whose step alone is clear, as before.
pub(super) fn clear_aside(
    fixed: &Fixed,
    (load, but): (&Load, &[sim::activity::carry::Quad]),
    from: Ends,
    u: [i64; 2],
    (l, bodies, others): (Vec3, &[[i64; 2]], &[[i64; 2]]),
    to: Option<(Ends, bool)>,
    (held, told): (&[[i64; 2]], &[[i64; 2]]),
) -> Vec<[i64; 2]> {
    let unit = |u: [i64; 2]| {
        let n = apart(Vec3::new(u[0], 0, u[1]), Vec3::ZERO).max(1);
        [u[0] * 1_000_000 / n, u[1] * 1_000_000 / n]
    };
    let u = unit(u);
    let mid = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
    // Each candidate: how far the crew moves, as the leader's point moves.
    let mut moves: Vec<[i64; 2]> = Vec::new();
    for m in [1, 2] {
        for d in [[-u[1], u[0]], [u[1], -u[0]], [-u[0], -u[1]]] {
            moves.push([d[0] * m, d[1] * m]);
        }
    }
    if let Some((goal, _)) = to {
        // Short of the goal along its line, or beside it, the load as it is held now.
        let g = unit([goal.0[0] - goal.1[0], goal.0[1] - goal.1[1]]);
        let (gm, fm) = (mid(goal), mid(from));
        for m in [1, 2, 3] {
            for d in [[-g[0], -g[1]], [-g[1], g[0]], [g[1], -g[0]]] {
                moves.push([gm[0] + d[0] * m - fm[0], gm[1] + d[1] * m - fm[1]]);
            }
        }
    }
    let step_clear = |d: [i64; 2]| {
        let shifted = (
            [from.0[0] + d[0], from.0[1] + d[1]],
            [from.1[0] + d[0], from.1[1] + d[1]],
        );
        // A body's way: its square swept from where it stands to `d` on (a hair inside its radius, so a body that
        // stands against a box is not held to meet it).
        let r = sim::ground::HUMAN_RADIUS * 1000 - 10_000;
        let n = apart(Vec3::new(d[0], 0, d[1]), Vec3::ZERO).max(1);
        let (v, w) = ([d[0] * r / n, d[1] * r / n], [-d[1] * r / n, d[0] * r / n]);
        let walks = |p: &[i64; 2]| {
            let (a, b) = (*p, [p[0] + d[0], p[1] + d[1]]);
            let q = [
                [a[0] - v[0] - w[0], a[1] - v[1] - w[1]],
                [b[0] + v[0] - w[0], b[1] + v[1] - w[1]],
                [b[0] + v[0] + w[0], b[1] + v[1] + w[1]],
                [a[0] - v[0] + w[0], a[1] - v[1] + w[1]],
            ];
            // #8998: nor through another body (where it stands, a body's room about it).
            fixed.hit(&q).is_none()
                && others
                    .iter()
                    .all(|o| quad_distance(&q, *o) >= sim::ground::HUMAN_RADIUS * 1000)
        };
        // #9011: and the load's own sweep, and the carriers', clear of every other body.
        (bodies.iter().all(walks)
            && sim::activity::carry::way(fixed, load, from, shifted, but).is_ok()
            && sweep_clear(from, shifted, others, load.half_width))
        .then_some(shifted)
    };
    let near = |list: &[[i64; 2]], p: [i64; 2]| {
        list.iter()
            .any(|t| apart(Vec3::new(t[0] - p[0], 0, t[1] - p[1]), Vec3::ZERO) < TOLD_AGAIN)
    };
    let aside = |on: bool, fresh: bool| {
        let mut out = Vec::new();
        for d in &moves {
            if out.len() >= 2 {
                break;
            }
            // #9011: never where the crew was held before (back and forth), and a point told before only when no
            // other is clear.
            let point = [l.x + d[0], l.z + d[1]];
            if near(held, point) || (fresh && near(told, point)) {
                continue;
            }
            let Some(shifted) = step_clear(*d) else {
                continue;
            };
            let on_ok = match to {
                Some((goal, front)) if on => {
                    swing_clear(fixed, load, shifted, goal, front, but, others)
                }
                _ => true,
            };
            if on_ok {
                out.push(point);
            }
        }
        out
    };
    // With a goal, points whose way on is clear first (#5571); a point told before only when nothing else is clear.
    let tries: &[(bool, bool)] = match to {
        Some(_) => &[(true, true), (true, false), (false, true), (false, false)],
        // As before #5571: a metre or two aside or back.
        None => &[(false, true), (false, false)],
    };
    tries
        .iter()
        .map(|(on, fresh)| aside(*on, *fresh))
        .find(|p| !p.is_empty())
        .unwrap_or_default()
}

/// Whether led carry `carry`'s load, its carriers at `from`, is carried clear of `fixed` (but `but`) to where they
/// stand at `to` as a crew walk takes it (#5571): the leader's end (the front, if `front`) straight there, the load's
/// heading turned with it from its heading now to its heading there, each piece checked as
/// [`sim::activity::carry::way`] checks a step.
pub(super) fn swing_clear(
    fixed: &Fixed,
    load: &Load,
    from: Ends,
    to: Ends,
    front: bool,
    but: &[sim::activity::carry::Quad],
    others: &[[i64; 2]],
) -> bool {
    let (p0, p1) = if front {
        (from.0, to.0)
    } else {
        (from.1, to.1)
    };
    let h = |e: Ends| [e.0[0] - e.1[0], e.0[1] - e.1[1]];
    let (h0, h1) = (h(from), h(to));
    // More than a quarter turn is no crew walk's (`Engine::turn_of`), and the blend below would pass through nothing.
    if i128::from(h0[0]) * i128::from(h1[0]) + i128::from(h0[1]) * i128::from(h1[1]) <= 0 {
        return false;
    }
    let len = |v: [i64; 2]| apart(Vec3::new(v[0], 0, v[1]), Vec3::ZERO);
    let span = len(h0).max(1);
    let far = len([p1[0] - p0[0], p1[1] - p0[1]]) + len([h1[0] - h0[0], h1[1] - h0[1]]);
    let n = (far / 250_000).clamp(1, 80);
    let lerp =
        |a: i64, b: i64, k: i64| a + (i128::from(b - a) * i128::from(k) / i128::from(n)) as i64;
    let at = |k: i64| {
        let p = [lerp(p0[0], p1[0], k), lerp(p0[1], p1[1], k)];
        let v = [lerp(h0[0], h1[0], k), lerp(h0[1], h1[1], k)];
        let m = len(v).max(1);
        let v = [
            (i128::from(v[0]) * i128::from(span) / i128::from(m)) as i64,
            (i128::from(v[1]) * i128::from(span) / i128::from(m)) as i64,
        ];
        if front {
            (p, [p[0] - v[0], p[1] - v[1]])
        } else {
            ([p[0] + v[0], p[1] + v[1]], p)
        }
    };
    // #9011: each piece clear of every other body too (one standing still on the goal line holds it up again).
    (0..n).all(|k| {
        sim::activity::carry::way(fixed, load, at(k), at(k + 1), but).is_ok()
            && sweep_clear(at(k), at(k + 1), others, load.half_width)
    })
}

/// #9011: for a held-up crew, where it was held and the points aside it was told (plan µm).
pub(super) type AsideTold = (Vec<[i64; 2]>, Vec<[i64; 2]>);

/// #9011: how near a point aside may come to one told before for the same crew, or to where it was held before, and
/// still be told (µm): the walk's own tolerance at its goal, and slack.
const TOLD_AGAIN: i64 = 500_000;

/// #9011: whether a crew whose carriers stand at `a` and step to `b` keeps clear of each body standing at `others`:
/// the line between the carriers sweeps no nearer than a body's radius and the load's half width (`half_width`, µm,
/// as `carry_room` keeps a body off a load's side), and each carrier's own way no nearer than two bodies keep. One
/// already nearer (a body the crew is pressed against) only holds it when the step, or its sweep, brings it nearer
/// still.
pub(super) fn sweep_clear(a: Ends, b: Ends, others: &[[i64; 2]], half_width: i64) -> bool {
    let r = sim::ground::HUMAN_RADIUS * 1000;
    let m = r + half_width;
    let seg = |p: [i64; 2], q: [i64; 2], o: [i64; 2]| quad_distance(&[p, q, q, p], o);
    // A cheap reject first: a body farther than the margin from everything the step covers is clear of it.
    let (lo, hi) = [a.0, a.1, b.0, b.1].iter().fold(
        ([i64::MAX, i64::MAX], [i64::MIN, i64::MIN]),
        |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        },
    );
    let reach = m.max(2 * r);
    others.iter().all(|&o| {
        if o[0] < lo[0] - reach
            || o[0] > hi[0] + reach
            || o[1] < lo[1] - reach
            || o[1] > hi[1] + reach
        {
            return true;
        }
        let load = quad_distance(&[a.0, a.1, b.1, b.0], o);
        let (was, now) = (seg(a.0, a.1, o), seg(b.0, b.1, o));
        let load_ok = load >= m || (was < m && now >= was && load >= was);
        let walk_ok = |p: [i64; 2], q: [i64; 2]| {
            let (start, end) = (seg(p, p, o), seg(q, q, o));
            seg(p, q, o) >= 2 * r
                || (start < 2 * r && end >= start && seg(p, q, o) >= start.min(end))
        };
        load_ok && walk_ok(a.0, b.0) && walk_ok(a.1, b.1)
    })
}

/// Where led carry `carry`'s carriers stand when its leader's walk reaches its goal (#5571), `(front, back)` on the
/// plan, from its ends `now`: the leader's end at the goal, the load turned to the walk's heading there (`led.turn`)
/// or kept as it is (`led.goal`); and whether the front leads. None when the walk names no goal.
pub(super) fn goal_ends(carry: &Carry, led: &Led, front: Id, now: Ends) -> Option<(Ends, bool)> {
    let leads = led.front == front;
    let h = [now.0[0] - now.1[0], now.0[1] - now.1[1]];
    let (at, h) = match (led.turn, led.goal) {
        (Some((at, h)), _) => (at, h),
        (None, Some(g)) => ([g.x, g.z], h),
        _ => return None,
    };
    let n = apart(Vec3::new(h[0], 0, h[1]), Vec3::ZERO).max(1);
    let now_span = apart(
        Vec3::new(now.0[0] - now.1[0], 0, now.0[1] - now.1[1]),
        Vec3::ZERO,
    );
    let span = if carry.span > 0 {
        led_span(carry, led)
    } else {
        now_span
    };
    let v = [
        (i128::from(h[0]) * i128::from(span) / i128::from(n)) as i64,
        (i128::from(h[1]) * i128::from(span) / i128::from(n)) as i64,
    ];
    let ends = if leads {
        (at, [at[0] - v[0], at[1] - v[1]])
    } else {
        ([at[0] + v[0], at[1] + v[1]], at)
    };
    Some((ends, leads))
}

/// Member `k`'s place in carry `carry` (`body`, the `k`th of its members), `[along, across]` from its middle in its
/// frame, µm: the front (`k` 0) half its span ahead and the back (1) half behind, each `out` beyond ([`Led::out`]), and
/// each side where it stood at the lift or take; None for a member with no place. The one rule both a crew walk's goal
/// ([`Engine::crew_walk_goal`]) and its keepers' places ([`Engine::carry_follows`]) measure an end's place by (#7315).
pub(super) fn crew_place(carry: &Carry, k: usize, body: Id, out: i64) -> Option<[i64; 2]> {
    match k {
        0 => Some([carry.span / 2 + out, 0]),
        1 => Some([-carry.span / 2 - out, 0]),
        _ => carry
            .sides
            .iter()
            .find(|(s, _)| *s == body)
            .map(|(_, p)| *p),
    }
}

/// The span between a led carry's ends on its leader's walk, µm: its span at the lift or take, and both ends beyond
/// their places as far as the walk has them ([`Led::out`], #7181).
fn led_span(carry: &Carry, led: &Led) -> i64 {
    carry.span + 2 * led.out
}

/// The span a led carry's ends keep now, standing `now` apart, µm: their span at the lift or take, or as far beyond as
/// the walk takes them ([`led_span`]), whichever is nearest (#7181: they go beyond by the share of the way walked).
pub(super) fn span_now(carry: &Carry, led: Option<&Led>, now: i64) -> i64 {
    led.map_or(carry.span, |l| span_kept(carry.span, l, now))
}

/// The span a led walk's ends keep, standing `now` apart, its carry's own span `span`, µm (#7576): between as far beyond
/// as they stood as the walk began ([`Led::out_from`]) and as far as it takes them ([`Led::out`]), in or out.
pub(super) fn span_kept(span: i64, led: &Led, now: i64) -> i64 {
    let (a, b) = (span + 2 * led.out_from, span + 2 * led.out);
    now.clamp(a.min(b), a.max(b))
}

/// The offset a walk keeps its ends beyond their places by when they stand `from` beyond and its goal needs none
/// (#7576): the least of none, half and all of `from` at which every end's straight way to its place is ground
/// (`clear`), else `from`: they come back in only where they can walk.
pub(super) fn least_clear(from: i64, clear: impl Fn(i64) -> bool) -> i64 {
    [0, from / 2, from]
        .into_iter()
        .find(|o| clear(*o))
        .unwrap_or(from)
}

/// [`goal_ends`]'s carriers' ends as the ends of the held outline there (#6152, `Carry::held_ends`): about the node its
/// carriers hold off their middle, as the way is checked.
pub(super) fn held_goal(carry: &Carry, (ends, leads): (Ends, bool)) -> Option<(Ends, bool)> {
    Some((carry.held_ends(ends).ok()?, leads))
}

/// Points on the plan as a next names them: `x,z or x,z` (metres).
pub(super) fn points(p: &[[i64; 2]]) -> String {
    p.iter()
        .map(|p| format!("{},{}", metres(p[0]), metres(p[1])))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Which request this crew can make for this load once it rests and everyone is at a grip.
/// The request itself still checks authority, possession, hands, reach and clearance.
#[derive(Clone, Copy)]
pub(super) enum Recovery {
    Take,
    Lift,
}

impl Engine {
    /// #9505: in a world with assembly, the crew and load must both be kinds the take accepts.
    /// A non-part needs a liftable entry. As before, name no step in worlds without assembly.
    pub(super) fn carry_recovery(&self, tree: &Tree, carry: &Carry) -> Option<Recovery> {
        let asm = self.asm.as_ref()?;
        let crew = tree.node(tree.handle(carry.activity)?)?;
        let load = tree.node(tree.handle(carry.board)?)?;
        let kind = load.kind().as_str();
        let n = self.activities.members(carry.activity)?.len();
        if n < 2
            || self.landing_refused(carry.activity)
            || !self.activities.started(carry.activity)
            || !is_carry(&self.rules, crew.kind().as_str())
            || self.held_boxes.contains(plain(kind))
            || crate::assembly::stored_held_box(tree, carry.board)
        {
            return None;
        }
        self.readable(plain(kind)).ok()?;
        let stated = self.loads.for_kind(kind);
        if stated.is_some_and(|l| (n as u64) < l.crew || n > l.most()) {
            return None;
        }
        if asm.is_part(kind) {
            return asm
                .structure()
                .is_crew(crew.kind().as_str())
                .then_some(Recovery::Take);
        }
        stated.map(|_| Recovery::Lift)
    }
}

/// A separated crew needs its grips again. While the landing is being judged (#7408), it may still be refused.
pub(super) fn after_set_down(carry: &Carry, clear: &str, step: Option<Recovery>) -> String {
    let rest = carry.track.last().map_or(Vec3::ZERO, |s| s.1);
    let down = format!("set down at {},{} m{clear}", metres(rest.x), metres(rest.z));
    let (crew, load) = (show(carry.activity), show(carry.board));
    match step {
        Some(Recovery::Take) => format!("{down}; next: part take {crew} {load}"),
        Some(Recovery::Lift) => {
            format!("{down}; return to the grips once it rests; next: carry lift {crew} {load}")
        }
        None => down,
    }
}

/// The words of a carry stopped by fixed geometry (#5533): what it met, where it came down and how to take it up.
/// For an ordinary load keep the points aside separate from the lift, without promising a route to the goal.
pub(super) fn blocked_words(
    carry: &Carry,
    thing: Option<Id>,
    said: &str,
    clear: &str,
    aside: &[[i64; 2]],
    step: Option<Recovery>,
) -> String {
    let what = thing.map_or_else(
        || "the load met fixed geometry".to_owned(),
        |t| format!("the load met {}", show(t)),
    );
    let down = after_set_down(carry, clear, step);
    let then = match (step, aside) {
        (Some(Recovery::Take), []) => {
            " (no point a metre or two aside is clear of it: take it, then carry it another way)"
                .to_owned()
        }
        (Some(Recovery::Take), _) => format!(
            ", then carry to {} {}, then on",
            show(carry.activity),
            points(aside)
        ),
        (_, []) => String::new(),
        _ => format!("; clear aside: {}", points(aside)),
    };
    // #8885: what was compared (the load's heights and the box's, now said too) comes last. An answer's detail holds
    // 240 bytes, and the set-down and the next, which a carrier acts on, are never the part cut. #8961: what was
    // compared is said whole or not at all, never cut inside a number (a height cut short reads as another height).
    let head = format!("{what}; {down}{then}");
    if said.is_empty() || head.len() + 2 + said.len() > replica::intents::DETAIL_MOST {
        return head;
    }
    format!("{head}; {said}")
}

/// µm as metres, to the mm: `-6.951`.
pub(crate) fn metres(v: i64) -> String {
    let (sign, mm) = (if v < 0 { "-" } else { "" }, v.unsigned_abs() / 1000);
    format!("{sign}{}.{:03}", mm / 1000, mm % 1000)
}

/// What a carrier off its place says (#5441): who, how far, where it stands and its place, and what is in its way.
pub(super) fn off_words(o: &Off, thing: Option<Id>) -> String {
    let way = thing.map_or("nothing in its way".to_owned(), |t| {
        format!("in its way: {}", show(t))
    });
    format!(
        "{} is {} mm off its place (at {},{} m; place {},{}); {way}",
        show(o.who),
        o.over / 1000,
        metres(o.at.x),
        metres(o.at.z),
        metres(o.place.x),
        metres(o.place.z)
    )
}

/// The fields a carry broken off by a carrier off its place adds to its `souls:carry-set-down` (#5441): 4 the carrier,
/// 5 how far off its place (µm), 6 the thing in its way (absent when none).
pub(super) fn off_fields(o: &Off, thing: Option<Id>) -> BTreeMap<u64, Value> {
    let mut f = BTreeMap::from([
        (4, o.who.to_value()),
        (5, Value::Uint(o.over.unsigned_abs())),
    ]);
    if let Some(t) = thing {
        f.insert(6, t.to_value());
    }
    f
}

/// The entry that sets ride `thing`'s fields `ends` back (N14, a trip's end): those that hold another value; none when
/// every one holds it already or is unset.
pub(super) fn trip_end(
    live: &Tree,
    thing: Id,
    ends: &[(u64, Value)],
    now: Micros,
) -> Option<Effect> {
    let node = live.handle(thing).and_then(|h| live.node(h))?;
    let changes: Vec<_> = ends
        .iter()
        .filter(|(n, to)| node.fields().get(n).is_some_and(|v| v != to))
        .map(|(n, to)| crate::carrier::set(thing, *n, to.clone()))
        .collect();
    if changes.is_empty() {
        return None;
    }
    match crate::carrier::entry(live, thing, changes, now, Cause::World, Actor::World) {
        Ok(e) => Some(e),
        Err(r) => {
            eprintln!("worldd: {}'s trip does not end: {r}", show(thing));
            None
        }
    }
}
