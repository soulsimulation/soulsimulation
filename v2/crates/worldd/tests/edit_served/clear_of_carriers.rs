//! #8486: a part stays clear of the carriers who hold it as it leaves its supports. One part seated on its supports
//! in a served world, both carriers standing to the same side of it with every hand in reach, then by the Souls' own
//! intents: unseat (the release), a first carried walk, and the put back into its place (the return). Every sample
//! the world wrote of the crew's node is read back from the log with where each carrier stood then, and the part's own
//! box at that sample is measured against each carrier's body (a standing cylinder of its class's radius and its
//! height). The world must either keep the part clear of both bodies at every sample or refuse the release before the
//! part moves, saying why and what to do next.
use super::*;
use replica::effects::{Body, Change};
use sim::activity::carry::Load;
use sim::activity::carry::grips::{GRIPS, Holds};

/// Where the two carriers stand to take the part up, from its middle, mm: `[across, along]` its length, the front at
/// its − end and then the back.
#[derive(Clone, Copy)]
struct Beside {
    stand: [[i64; 2]; 2],
    /// The first carrier in the world's small body.
    small: bool,
}

/// How the part leaves what it rests on: unseated from its place on its supports, or taken or lifted from the ground
/// it lies on.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Unseat,
    Take,
    Lift,
}

/// One sample of the crew's node: its time, its pose on the ground, and where each carrier stood by then.
type Sample = (i64, (Vec3, Quat), [Vec3; 2]);

/// Every sample of `crew`'s node in the world's log, in order, each with where `bodies` last stood by its part.
fn samples(w: &Seeded, crew: Id, bodies: [Id; 2]) -> Vec<Sample> {
    let mut at: [Option<Vec3>; 2] = [None; 2];
    let mut out = Vec::new();
    for p in logged_all(w) {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                for k in 0..2 {
                    if bodies[k] == b {
                        at[k] = Some(pose.position);
                    }
                }
            }
        }
        for e in &p.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                if let Change::Motion(h) = &c.change
                    && h.node == crew
                    && let [Some(a), Some(b)] = at
                {
                    out.push((h.at, (h.pose.position, h.pose.orientation), [a, b]));
                }
            }
        }
    }
    out
}

fn mm(v: i64) -> f64 {
    v as f64 / 1000.0
}

/// How far the point `p` is outside the convex outline of `points` on the plan, mm: negative when inside, by how far
/// it is from the nearest edge.
fn outside(points: &[[f64; 2]], p: [f64; 2]) -> f64 {
    // The convex hull, counter-clockwise (monotone chain).
    let mut s = points.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s.dedup();
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let it: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 {
            Box::new(s.iter())
        } else {
            Box::new(s.iter().rev())
        };
        for q in it {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], *q) <= 0.0
            {
                hull.pop();
            }
            hull.push(*q);
        }
        hull.pop();
    }
    let n = hull.len();
    let mut inside = true;
    let mut near = f64::MAX;
    for i in 0..n {
        let (a, b) = (hull[i], hull[(i + 1) % n]);
        if cross(a, b, p) < 0.0 {
            inside = false;
        }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        let t = if l2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0)
        };
        let (cx, cz) = (a[0] + t * dx, a[1] + t * dz);
        near = near.min(((p[0] - cx).powi(2) + (p[1] - cz).powi(2)).sqrt());
    }
    if inside { -near } else { near }
}

/// The part's own box with the crew's node at `node` (the part in the node's slot at `slot`), against a body standing
/// at `feet` (radius and height mm): how far the body's edge is from the box on the plan (negative: the box's outline
/// is over the body's), how far apart they are in height (negative: they share heights), and the clearance: the plan's
/// when they share heights, else the larger of the two.
fn clearance(
    load: &Load,
    node: (Vec3, Quat),
    slot: (Vec3, Quat),
    feet: Vec3,
    (radius, height): (i64, i64),
) -> (f64, f64, f64) {
    let rot = node.1.then(slot.1).unwrap();
    let origin = node.0.plus(node.1.rotate(slot.0).unwrap()).unwrap();
    let centre = origin.plus(rot.rotate(load.middle).unwrap()).unwrap();
    let h = load.half;
    let mut plan = Vec::new();
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for k in 0..8 {
        let s = |b: i64, v: i64| if k & b == 0 { v } else { -v };
        let c = centre
            .plus(
                rot.rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
                    .unwrap(),
            )
            .unwrap();
        plan.push([mm(c.x), mm(c.z)]);
        low = low.min(mm(c.y));
        high = high.max(mm(c.y));
    }
    let on_plan = outside(&plan, [mm(feet.x), mm(feet.z)]) - radius as f64;
    let (b0, b1) = (mm(feet.y), mm(feet.y) + height as f64);
    let up = (low - b1).max(b0 - high);
    let clear = if up < 0.0 { on_plan } else { on_plan.max(up) };
    (on_plan, up, clear)
}

/// The lowest clearance of each carrier over `samples`, with the sample it was at.
fn lowest(
    load: &Load,
    slot: (Vec3, Quat),
    samples: &[Sample],
    bodies: [(i64, i64); 2],
) -> [(f64, usize); 2] {
    let mut out = [(f64::MAX, 0); 2];
    for (i, (_, node, feet)) in samples.iter().enumerate() {
        for k in 0..2 {
            let c = clearance(load, *node, slot, feet[k], bodies[k]).2;
            if c < out[k].0 {
                out[k] = (c, i);
            }
        }
    }
    out
}

/// The run: the part seated by its own crew from its end places, then released by a crew standing as `beside` says
/// (none: at its own end places, the control), carried a first walk, and put back. Prints what it measured; fails
/// when the part's box is ever deeper in a carrier's body than where it rested. `refused`: the world refuses it from
/// there, the part not moved, and it goes through from the two places the refusal names.
fn released(tag: &str, shade: bool, beside: Option<Beside>, how: How, refused: bool) {
    let small = beside.is_some_and(|b| b.small);
    let large = tag.ends_with("-large");
    let bodies_json = (small||large).then(|| {
        format!(
            r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"{}","hash":"{}","size":"{}","height":1750,"hover":0}}]}}"#,
            if large {crate::LARGE} else {crate::SMALL},
            "53".repeat(32),if large {"large"} else {"small"}
        )
    });
    let (mut y, site, stock, slot) =
        super::supported_sized(tag, shade, false, false, bodies_json.as_deref(), |_| {});
    let file = if shade {
        "carpentry/timber_rail.json"
    } else {
        "construction/deck_beam.json"
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = json::parse(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap();
    let load = Load::of(&entry).unwrap();
    let [back, front] = load.places().map(|p| p / 1000);
    // Where its seat's middle is from the site's, and where its own crew stands to carry it in, mm.
    let (seat_x, ends, out) = if shade {
        (-850, [back, front], -1_750)
    } else {
        (-572, [-1_780, 1_780], -1_072)
    };
    let sizes = [
        if large {
            (500, 1750)
        } else if small {
            (200, 1_750)
        } else {
            (280, 1_750)
        },
        (280, 1_750),
    ];
    if large {
        crate::wear_preset(&mut y.hands[0], crate::LARGE);
    } else if small {
        crate::wear_preset(&mut y.hands[0], crate::SMALL);
    }
    let into = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);

    // Seated by its own crew from its ends, as the fixtures that already pass seat it.
    let (seat_x, home) = match how {
        How::Unseat => (seat_x, site),
        _ => (-4_000, y.w.ground),
    };
    if how == How::Unseat {
        y.walk(
            &[(0, (-4_000, ends[0])), (5, (-4_000, ends[1]))],
            "to the stock's ends",
        );
        let c = y.crew(0, &[5]);
        y.ok(0, "part:take", c, Yard::part(stock), "stock taken");
        y.walk(
            &[(0, (out, ends[0])), (5, (out, ends[1]))],
            "carried beside its seat",
        );
        y.ok(0, "part:put", c, into.clone(), "seated");
        assert_eq!(where_is(&y.w, stock).0, Some(site), "seated in its place");
        y.leave(0, c);
        y.leave(5, c);
    }
    let lay = {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        sim::ground::scene::xform_to(t, t.handle(stock).unwrap(), t.handle(y.w.ground).unwrap())
            .unwrap()
    };

    // The release's crew at its places.
    let stand = match beside {
        Some(b) => b.stand.map(|[across, along]| (seat_x + across, along)),
        // The control: beyond the part's ends, 120 mm off its line (`shade_a_rail_set_in_by_its_crew...`).
        None => [(seat_x + 120, back - 100), (seat_x - 120, front + 100)],
    };
    y.walk(&[(0, stand[0]), (5, stand[1])], "to the release's places");
    let ids = [0, 5].map(|k| body_of(&y.w, y.w.souls[k]));
    let mut feet = ids.map(|b| body_at(&y.w, b));
    let mut rest = [0.0; 2];
    let c = y.crew(0, &[5]);
    println!(
        "#8486 {tag}: part {} lies at {:?} turned {:?}; its box {} x {} x {} mm",
        file,
        lay.pos,
        lay.rot.parts(),
        load.half.x / 500,
        load.half.y / 500,
        load.half.z / 500
    );
    for k in 0..2 {
        let at_rest = clearance(
            &load,
            (lay.pos, lay.rot),
            (Vec3::ZERO, Quat::IDENTITY),
            feet[k],
            sizes[k],
        );
        rest[k] = at_rest.2;
        println!(
            "#8486 {tag}: carrier {k} radius {} mm height {} mm stands at ({:.0}, {:.0}) mm, {:.0} mm across and {:.0} mm along from the part's origin; before the release: plan gap {:.0} mm, height gap {:.0} mm, clearance {:.0} mm",
            sizes[k].0,
            sizes[k].1,
            mm(feet[k].x),
            mm(feet[k].z),
            mm(feet[k].x - lay.pos.x),
            mm(feet[k].z - lay.pos.z),
            at_rest.0,
            at_rest.1,
            at_rest.2
        );
    }
    let verb = match how {
        How::Unseat => "part:unseat",
        How::Take => "part:take",
        How::Lift => "carry:lift",
    };
    let mut got = y.act(0, verb, c, Yard::part(stock), "released");
    if tag.starts_with("i9383") {
        eprintln!(
            "CHECK lift {tag} decision {} {} {:?}",
            got.kind, got.reason, feet
        );
    }
    let refused = if tag.starts_with("i9383-scan") {
        eprintln!("CHECK say {tag} {}", got.detail);
        if got.reason == "carry-grip-out-of-reach" {
            return;
        }
        got.kind != 1
    } else {
        refused
    };
    assert_eq!(got.kind != 1, refused, "refused or not: {got:?}");
    if refused {
        // Refused: nothing moved, and the words say what to do.
        println!(
            "#8486 {tag}: the release was refused {}: {}",
            got.reason, got.detail
        );
        let now = {
            let (copy, _) = served_copy(&y.w);
            let t = copy.tree();
            sim::ground::scene::xform_to(t, t.handle(stock).unwrap(), t.handle(y.w.ground).unwrap())
                .unwrap()
        };
        assert_eq!(where_is(&y.w, stock).0, Some(home), "still in its place");
        assert_eq!((now.pos, now.rot), (lay.pos, lay.rot), "the part not moved");
        assert_eq!(got.reason, "part.through-holder", "{got:?}");
        // Its places, and only those, are what a Soul acts on: both go there and ask again.
        let next = got.detail.split("next:").nth(1).expect("a next step");
        let said: Vec<i64> = (next.split([' ', ',']))
            .filter_map(|w| w.strip_prefix("x=").or(w.strip_prefix("z=")))
            .map(|v| v.parse().unwrap())
            .collect();
        let [bx, bz, fx, fz] = said[..] else {
            panic!("a place for the back and one for the front: {got:?}")
        };
        let to = [(fx - y.x, fz - y.z), (bx - y.x, bz - y.z)];
        y.walk(&[(0, to[0]), (5, to[1])], "to the places the refusal names");
        feet = ids.map(|b| body_at(&y.w, b));
        for k in 0..2 {
            let lies = (Vec3::ZERO, Quat::IDENTITY);
            rest[k] = clearance(&load, (lay.pos, lay.rot), lies, feet[k], sizes[k]).2;
            assert!(rest[k] >= 0.0, "clear of it there: {:.0} mm", rest[k]);
        }
        got = y.act(0, verb, c, Yard::part(stock), "released from there");
        assert_eq!(got.kind, 1, "goes through from the places named: {got:?}");
    }
    pass(&y.w, Duration::from_secs(5));
    assert_eq!(where_is(&y.w, stock).0, Some(c), "the part rides its crew");
    let slot_pose = {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let p = t.node(t.handle(stock).unwrap()).unwrap().place().unwrap();
        (p.position, p.orientation)
    };
    // Each carrier's hands as the world said them, at the part's place before it moved.
    let holds = logged(&y.w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&c.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .next()
        .expect("its holds");
    for hold in &holds.holds {
        let k = ids.iter().position(|b| *b == hold.body).unwrap();
        for hand in hold.hands {
            let p = lay.pos.plus(lay.rot.rotate(hand).unwrap()).unwrap();
            println!(
                "#8486 {tag}: carrier {k} holds {} with a hand at ({:.0}, {:.0}, {:.0}) mm: {:.0} mm from its feet on the plan, {:.0} mm above them",
                hold.grip,
                mm(p.x),
                mm(p.y),
                mm(p.z),
                (mm(p.x - feet[k].x).powi(2) + mm(p.z - feet[k].z).powi(2)).sqrt(),
                mm(p.y - feet[k].y)
            );
        }
    }
    let mut phases = Vec::new();
    let all = samples(&y.w, c, ids);
    phases.push(("release", 0, all.len()));
    if tag.starts_with("i9383") {
        eprintln!(
            "CHECK {tag} slot {slot_pose:?} lay {:?} turn {:?} radii {sizes:?}",
            lay.pos,
            lay.rot.parts()
        );
        for hold in &holds.holds {
            eprintln!(
                "CHECK {tag} grip {} {:?} {:?}",
                ids.iter().position(|b| *b == hold.body).unwrap(),
                hold.grip,
                hold.hands
            );
        }
        assert!(!all.is_empty());
        let mut deeper = false;
        for (tick, node, stood) in &all {
            for k in 0..2 {
                let (plan, up, gap) = clearance(&load, *node, slot_pose, stood[k], sizes[k]);
                eprintln!(
                    "CHECK {tag} {tick} {k} feet {:?} node {:?} turn {:?} edge {:.3} up {up:.3} gap {gap:.3}",
                    stood[k],
                    node.0,
                    node.1.parts(),
                    plan + sizes[k].0 as f64
                );
                deeper |= gap < rest[k].min(0.) - 1.;
            }
        }
        if tag.starts_with("i9383-scan") {
            eprintln!(
                "CHECK min {tag} {:?} retry {refused}",
                lowest(&load, slot_pose, &all, sizes)
            );
        }
        assert!(!deeper, "lifted through a carrier");
        if tag == "i9383-beam" {
            let tick = world_tick(&y.w);
            y.hands.clear();
            let _ = y._s.child.kill();
            let _ = y._s.child.wait();
            y._s = super::super::member_part::restart_on_time(&y.w, tick);
            y._s.line("listening ", 120);
            std::thread::sleep(Duration::from_secs(3));
            let (parent, slot, at) = where_is(&y.w, stock);
            eprintln!(
                "CHECK restart {:?} {:?} {:?} orig {:?}",
                parent.map(replica::world_model::show),
                slot,
                at,
                lay.pos
            );
        }
        return;
    }

    // The carry's start: both walk 600 mm on, away from the seat on the side they stand.
    let away = match beside {
        Some(_) => 600,
        None => -600,
    };
    let now = ids.map(|b| body_at(&y.w, b));
    let to = |k: usize| ((now[k].x / 1000 - y.x) + away, now[k].z / 1000 - y.z);
    let (a, b) = (to(0), to(1));
    let g = y.w.ground;
    for (k, (dx, dz)) in [(0, a), (5, b)] {
        let p = y.at(dx, dz);
        y.hands[k].walk_to(g, p);
    }
    for k in [0, 5] {
        let got = socket_end(&mut y.hands[k].s);
        println!(
            "#8486 {tag}: the first carried walk of Soul {}: {got:?}",
            k + 1
        );
    }
    pass(&y.w, Duration::from_secs(1));
    let n = samples(&y.w, c, ids).len();
    phases.push(("carry start", phases[0].2, n));

    // The turn: a quarter turn asked of the carried part, whatever the world answers.
    let north = BTreeMap::from([(3, Value::Array(vec![int(0), int(0), int(-1_000_000)]))]);
    let east = BTreeMap::from([(3, Value::Array(vec![int(1_000_000), int(0), int(0)]))]);
    for (name, toward) in [("north", north), ("east", east)] {
        let turned = y.act(0, "carry:turn", c, toward, "turned");
        println!(
            "#8486 {tag}: the turn toward {name} answered kind {} {} {}",
            turned.kind, turned.reason, turned.detail
        );
        // On open ground a crew that has walked stands, and turns its load (the seated part's way is its site's).
        assert!(
            how == How::Unseat || turned.kind == 1,
            "it turns: {turned:?}"
        );
        pass(&y.w, Duration::from_secs(3));
    }
    let m = samples(&y.w, c, ids).len();
    phases.push(("turn", n, m));
    let n = m;

    // The return: put back into its place, or set down where it is carried.
    let back_in = match how {
        How::Unseat => y.act(0, "part:put", c, into, "put back"),
        _ => y.act(0, "carry:set-down", c, BTreeMap::new(), "set down"),
    };
    pass(&y.w, Duration::from_secs(5));
    let all = samples(&y.w, c, ids);
    phases.push(("return", n, all.len()));
    println!(
        "#8486 {tag}: the return answered kind {} {} {}; the part is on {:?}",
        back_in.kind,
        back_in.reason,
        back_in.detail,
        where_is(&y.w, stock).0.map(|p| p == home)
    );

    let mut failures = Vec::new();
    for (name, from, to) in phases {
        let part = &all[from..to];
        if part.is_empty() {
            println!("#8486 {tag}: {name}: no sample");
            continue;
        }
        let low = lowest(&load, slot_pose, part, sizes);
        let (first, last) = (part[0], part[part.len() - 1]);
        println!(
            "#8486 {tag}: {name}: {} samples over {} ms; the node from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0}) mm",
            part.len(),
            (last.0 - first.0) / 1000,
            mm(first.1.0.x),
            mm(first.1.0.y),
            mm(first.1.0.z),
            mm(last.1.0.x),
            mm(last.1.0.y),
            mm(last.1.0.z)
        );
        for k in 0..2 {
            let (c, i) = low[k];
            let (_, node, feet) = part[i];
            let (on_plan, up, _) = clearance(&load, node, slot_pose, feet[k], sizes[k]);
            println!(
                "#8486 {tag}: {name}: carrier {k} lowest clearance {c:.0} mm at sample {i} (+{} ms): plan gap {on_plan:.0} mm, height gap {up:.0} mm, feet at ({:.0}, {:.0}) mm, node at ({:.0}, {:.0}, {:.0}) mm",
                (part[i].0 - first.0) / 1000,
                mm(feet[k].x),
                mm(feet[k].z),
                mm(node.0.x),
                mm(node.0.y),
                mm(node.0.z)
            );
            // It keeps an overlap it had where it rested, and goes no deeper: 1 mm as it rises (its corners are
            // rounded), 5 mm as it is walked (a body's row and the load's are not of one instant).
            let kept = match rest[k] {
                r if r >= 0.0 => 0.0,
                r if name == "release" => r - 1.0,
                r => r - 5.0,
            };
            if c < kept {
                failures.push(format!(
                    "{name}: the part's box is {:.0} mm inside carrier {k}'s body, {:.0} mm at rest",
                    -c, -rest[k]
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "#8486 {tag}: the part went through its carriers: {failures:?}"
    );
}

/// The control: the rail released by a crew beyond its ends, already clear of where it comes down.
#[test]
fn i8486_control_a_seated_rail_released_from_beyond_its_ends_stays_clear() {
    released("i8486-rail-ends", true, None, How::Unseat, false);
}

/// The beam lying on the ground, lifted (`carry:lift`) by a crew 450 mm to one side of it, its front in a small body.
#[test]
fn i8486_a_lying_beam_lifted_from_beside_it_stays_clear_of_its_carriers() {
    released(
        "i8486-beam-lift",
        false,
        Some(Beside {
            stand: [[450, -850], [450, 850]],
            small: true,
        }),
        How::Lift,
        false,
    );
}

/// The control: the same beam on the ground taken (`part:take`) from the same places, which holds it straight above
/// where it lay.
#[test]
fn i8486_control_a_lying_beam_taken_from_beside_it_stays_clear_of_its_carriers() {
    released(
        "i8486-beam-take",
        false,
        Some(Beside {
            stand: [[450, -850], [450, 850]],
            small: false,
        }),
        How::Take,
        false,
    );
}

/// The beam lifted with its back carrier standing over its end, its front beside it: brought to their middle it would go
/// deeper into both, so it rises where it lies and keeps the overlap it had.
#[test]
fn i8486_a_beam_one_carrier_stands_over_is_lifted_no_deeper_into_it() {
    released(
        "i8486-beam-over",
        false,
        Some(Beside {
            stand: [[450, -850], [150, 1_200]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

/// The rail lifted by a crew beside it and so far from its grips that a hand of each does not reach it straight above
/// where it lies (each stands about 680 mm from its grip, 720 mm from the farther hand; 700 mm is the reach): refused before it moves, and lifted from the two places the refusal names.
#[test]
fn i8486_a_rail_out_of_reach_from_beside_it_is_lifted_from_the_places_the_refusal_names() {
    released(
        "i8486-rail-far",
        true,
        Some(Beside {
            stand: [[310, -765], [310, 835]],
            small: false,
        }),
        How::Lift,
        true,
    );
}

#[test]
fn i9383_beam() {
    released(
        "i9383-beam",
        false,
        Some(Beside {
            stand: [[400, -1500], [400, 1500]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_beam_small() {
    released(
        "i9383-beam-small",
        false,
        Some(Beside {
            stand: [[400, -1500], [400, 1500]],
            small: true,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_beam_large() {
    released(
        "i9383-beam-large",
        false,
        Some(Beside {
            stand: [[540, -1500], [540, 1500]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_rail() {
    released(
        "i9383-rail",
        true,
        Some(Beside {
            stand: [[420, -1660], [420, 1660]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_clear() {
    released(
        "i9383-clear",
        false,
        Some(Beside {
            stand: [[390, -1730], [390, 1730]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_rail_clear() {
    released(
        "i9383-rail-clear",
        true,
        Some(Beside {
            stand: [[380, -1880], [380, 1880]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_beam_near() {
    released(
        "i9383-beam-near",
        false,
        Some(Beside {
            stand: [[400, -1430], [400, 1430]],
            small: false,
        }),
        How::Lift,
        false,
    );
}
#[test]
fn i9383_edge_refused() {
    released(
        "i9383-edge-refused",
        true,
        Some(Beside {
            stand: [[640, -1685], [640, 1685]],
            small: false,
        }),
        How::Lift,
        true,
    );
}

#[test]
fn i9383_scan_600_1685() {
    released(
        "i9383-scan-600-1685",
        true,
        Some(Beside {
            stand: [[600, -1685], [600, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_610_1685() {
    released(
        "i9383-scan-610-1685",
        true,
        Some(Beside {
            stand: [[610, -1685], [610, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_615_1685() {
    released(
        "i9383-scan-615-1685",
        true,
        Some(Beside {
            stand: [[615, -1685], [615, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_620_1685() {
    released(
        "i9383-scan-620-1685",
        true,
        Some(Beside {
            stand: [[620, -1685], [620, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_625_1685() {
    released(
        "i9383-scan-625-1685",
        true,
        Some(Beside {
            stand: [[625, -1685], [625, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_630_1685() {
    released(
        "i9383-scan-630-1685",
        true,
        Some(Beside {
            stand: [[630, -1685], [630, 1685]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_600_1705() {
    released(
        "i9383-scan-600-1705",
        true,
        Some(Beside {
            stand: [[600, -1705], [600, 1705]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_610_1705() {
    released(
        "i9383-scan-610-1705",
        true,
        Some(Beside {
            stand: [[610, -1705], [610, 1705]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_620_1705() {
    released(
        "i9383-scan-620-1705",
        true,
        Some(Beside {
            stand: [[620, -1705], [620, 1705]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_600_1720() {
    released(
        "i9383-scan-600-1720",
        true,
        Some(Beside {
            stand: [[600, -1720], [600, 1720]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_590_1720() {
    released(
        "i9383-scan-590-1720",
        true,
        Some(Beside {
            stand: [[590, -1720], [590, 1720]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_580_1720() {
    released(
        "i9383-scan-580-1720",
        true,
        Some(Beside {
            stand: [[580, -1720], [580, 1720]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_570_1750() {
    released(
        "i9383-scan-570-1750",
        true,
        Some(Beside {
            stand: [[570, -1750], [570, 1750]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_580_1750() {
    released(
        "i9383-scan-580-1750",
        true,
        Some(Beside {
            stand: [[580, -1750], [580, 1750]],
            small: false,
        }),
        How::Lift,
        false,
    );
}

#[test]
fn i9383_scan_590_1750() {
    released(
        "i9383-scan-590-1750",
        true,
        Some(Beside {
            stand: [[590, -1750], [590, 1750]],
            small: false,
        }),
        How::Lift,
        false,
    );
}
