//! Whether those who do something together are near enough to begin it: asked at a yes (0.134 T1), and again when what
//! they agreed to begins later (#8136).

use replica::activity::Member;
use sim::activity::offer::{Agreed, Waits};

use super::*;
use crate::own_orders::Since;

/// Who is at what it ordered itself after its yes keeps an agreed activity from beginning (#8136).
pub(super) const NOT_FREE: &str = "together.not-free";

/// For a kind on the beat, whether `body`, in `role`, stands within twice that role's `within` of `asker`, on its floor:
/// `together.too-far`. One in a seat is on the floor its seat stands on, as for a join (#11933).
pub(super) fn in_step(
    (c, slots): (&Controller, &Slots),
    kind: &ActivityKind,
    role: &replica::activity::Role,
    asker: Id,
    body: Id,
) -> R<()> {
    let Some(within) = role.within.filter(|_| kind.beat) else {
        return Ok(());
    };
    let at = |b: Id| join_place(c, slots, b);
    let apart = match (at(asker), at(body)) {
        (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => Some(plan_gap(p0, p1)),
        _ => None,
    };
    let most = i128::from(within) * 2;
    if apart.is_none_or(|d| d > most) {
        return Err(refusal(
            "together.too-far",
            format!(
                "{}: {} from {}, its places are within {most} µm of each other: stand and walk over first",
                plain(kind.name.as_str()),
                apart.map_or("not on one floor".into(), |d| format!("{d} µm")),
                show(asker),
            ),
        ));
    }
    Ok(())
}

/// For a kind off the beat, whether the moves its roles name reach between the two of `pair`, the asker first, from the
/// places they will take, `ahead`, and each steps to its own no farther than the move reaches: `together.too-far`.
/// `feet`: where the two stand.
pub(super) fn in_reach(
    c: &Controller,
    library: &[Move],
    kind: &ActivityKind,
    pair: [Id; 2],
    mut feet: Feet,
    ahead: Vec<Option<Vec3>>,
) -> R<()> {
    if kind.beat {
        return Ok(());
    }
    let mut steps = Vec::new();
    for (b, p) in pair.into_iter().zip(ahead) {
        // A seated member is placed where it sits (`Bodies::take_places`).
        let seated = c.body(b).is_none_or(|m| m.pose.frame.slot.is_some());
        if let (Some(p), false, Some((_, now))) = (p, seated, feet.0.get_mut(&b)) {
            let (dx, dz) = (i128::from(now[0] - p.x), i128::from(now[1] - p.z));
            steps.push((
                b,
                i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX),
            ));
            *now = [p.x, p.z];
        }
    }
    let all = kind.roles.iter();
    for (mv, listed) in all.flat_map(|r| r.moves().map(|m| (m, r.at_own_place()))) {
        let of = |m: &&Move| m.name == *mv && sim::moves::at_other(m, listed);
        let Some(m) = library.iter().find(of) else {
            continue;
        };
        if let Some((b, step)) = steps.iter().find(|(_, s)| *s > m.reach) {
            return Err(refusal(
                "together.too-far",
                format!(
                    "{}: {} stands {step} µm from its place, it steps at most {} µm: walk up first",
                    mv.as_str(),
                    show(*b),
                    m.reach
                ),
            ));
        }
        match feet.distance(pair[0], &Effector::Held, None, pair[1], &m.contact) {
            Some(d) if d <= m.reach => {}
            d => {
                return Err(refusal(
                    "together.too-far",
                    format!(
                        "{}: {} µm apart, it reaches {} µm: stand closer, facing each other",
                        mv.as_str(),
                        d.map_or("not on one floor".into(), |d| d.to_string()),
                        m.reach
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Whether the members of `what` may begin now what they agreed to: none is at something it ordered itself after its yes
/// (`at_own`, [`crate::own_orders`]), and each is where its yes to the first of them would be taken. The words are the
/// world's to all of them, and name whom it waits for.
pub(super) fn agreed(
    (c, slots): (&Controller, &Slots),
    (library, tree, entries): (&[Move], &Tree, &Json),
    what: Agreed<'_>,
    at_own: &Since,
    now: Micros,
) -> Result<(), Waits> {
    let (kind, members) = (what.kind, what.members);
    let waits = |name, detail: String, who: Vec<Id>| Waits {
        why: refusal(name, detail),
        who,
    };
    let newer = |m: &&Member| {
        (at_own.get(&m.body)).is_some_and(|by| by.is_none_or(|order| order > what.since(m)))
    };
    let busy: Vec<Id> = members.iter().filter(newer).map(|m| m.body).collect();
    if !busy.is_empty() {
        let words = format!(
            "{} at something ordered since it was agreed, or asleep; it begins once all of you are free",
            are(&busy)
        );
        return Err(waits(NOT_FREE, words, busy));
    }
    let Some((asker, others)) = members.split_first() else {
        return Ok(());
    };
    let mut far = Vec::new();
    for m in others {
        let (Some(r0), Some(r1)) = (kind.role(&asker.role), kind.role(&m.role)) else {
            continue;
        };
        let pair = [asker.body, m.body];
        let mut near = in_step((c, slots), kind, r1, asker.body, m.body);
        if !kind.beat && kind.roles.iter().any(|r| r.moves().next().is_some()) {
            let two = [(pair[0], r0), (pair[1], r1)];
            near = laid_ahead(c, None, kind, step_of(library, kind), two).and_then(|ahead| {
                let feet = Feet::of(c, tree, entries, pair, now);
                in_reach(c, library, kind, pair, feet, ahead)
            });
        }
        if near.is_err() {
            far.push(m.body);
        }
    }
    if !far.is_empty() {
        let at = |b: Id| join_place(c, slots, b);
        let from = at(asker.body);
        let each = far.iter().map(|b| match (from, at(*b)) {
            (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => {
                let cm = plan_gap(p0, p1) / 10_000;
                format!("{} stands {}.{:02} m away", show(*b), cm / 100, cm % 100)
            }
            _ => format!("{} is on another floor", show(*b)),
        });
        let words = format!(
            "from {}: {}; it begins once you stand together",
            show(asker.body),
            each.collect::<Vec<_>>().join(", ")
        );
        return Err(waits("together.too-far", words, far));
    }
    let rests = |m: &Member| {
        let role = kind.role(&m.role)?;
        gets_up_for((c, slots), (library, tree), (kind, role), m.body).map(|how| (m.body, how))
    };
    let rest: Vec<(Id, &str)> = members.iter().filter_map(rests).collect();
    if let Some((_, how)) = rest.first() {
        let who: Vec<Id> = rest.iter().map(|(b, _)| *b).collect();
        let words = format!("{} {how}; it begins once all of you stand", are(&who));
        return Err(waits("together.not-standing", words, who));
    }
    Ok(())
}

/// What the members of an agreed activity are told of a wait the activities found themselves, in words that name nothing
/// of the other activity.
pub(super) fn told(w: Waits) -> Waits {
    let detail = match w.why.name {
        "body-in-activity" => format!(
            "{} in another activity; it begins once all of you are free",
            are(&w.who)
        ),
        "roles-unfilled" => format!("nobody is there yet as {}", w.why.detail),
        _ => return w,
    };
    Waits {
        why: refusal(w.why.name, detail),
        ..w
    }
}

/// The bodies `who`, as the beginning of a sentence on what they are at.
fn are(who: &[Id]) -> String {
    let names: Vec<String> = who.iter().map(|b| show(*b)).collect();
    let verb = if who.len() == 1 { "is" } else { "are" };
    format!("{} {verb}", names.join(", "))
}
