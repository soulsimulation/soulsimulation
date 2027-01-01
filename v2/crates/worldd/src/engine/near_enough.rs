//! Whether those who do something together are near enough to begin it: asked at a yes (0.134 T1), and again when what
//! they agreed to begins later (#8136).

use replica::activity::Member;

use super::*;

/// Who waits for what it ordered itself keeps an agreed activity from beginning (#8136).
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

/// Whether `members` may begin now what they agreed to: none is at something it ordered itself (`at_own`), and each is
/// where its yes to the first of them would be taken. The words are the world's to all of them.
pub(super) fn agreed(
    (c, slots): (&Controller, &Slots),
    (library, tree, entries): (&[Move], &Tree, &Json),
    (kind, members): (&ActivityKind, &[Member]),
    at_own: &BTreeSet<Id>,
    now: Micros,
) -> R<()> {
    if members.iter().any(|m| at_own.contains(&m.body)) {
        return Err(refusal(
            NOT_FREE,
            "one of you is at something of its own; it begins once all of you are free".into(),
        ));
    }
    let Some((asker, others)) = members.split_first() else {
        return Ok(());
    };
    let far = |_| {
        refusal(
            "together.too-far",
            "not all of you are near enough; it begins once you stand together".into(),
        )
    };
    for m in others {
        let (Some(r0), Some(r1)) = (kind.role(&asker.role), kind.role(&m.role)) else {
            continue;
        };
        in_step((c, slots), kind, r1, asker.body, m.body).map_err(far)?;
        let pair = [asker.body, m.body];
        if !kind.beat && kind.roles.iter().any(|r| r.moves().next().is_some()) {
            let two = [(pair[0], r0), (pair[1], r1)];
            let ahead = laid_ahead(c, None, kind, step_of(library, kind), two)?;
            let feet = Feet::of(c, tree, entries, pair, now);
            in_reach(c, library, kind, pair, feet, ahead).map_err(far)?;
        }
    }
    for m in members {
        if let Some(how) = kind
            .role(&m.role)
            .and_then(|r| gets_up_for((c, slots), (library, tree), (kind, r), m.body))
        {
            return Err(refusal(
                "together.not-standing",
                format!("one of you is {how}; it begins once all of you stand"),
            ));
        }
    }
    Ok(())
}
