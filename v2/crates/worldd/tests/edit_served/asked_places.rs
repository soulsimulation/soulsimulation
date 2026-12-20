//! #9009: a place asked for is answered on its true ground right after the ground by it changed, in a served world,
//! before its turn to be judged again comes (#8933's rule, there checked at the judging level only).
//!
//! A chair (of the seat world's fixture chair's kind, with the library's entries, made after 24 others so its places'
//! turns come last) and a narrow alcove a creator builds, open to the front only. A Soul asks to sit on the chair by
//! name:
//! - **The stale yes:** the creator moves the chair into an alcove with a crate in its opening, in one batch with 24
//!   moves of other chairs up to a long wall, whose places are due before the alcove chair's and have no ground (about
//!   120 lookups, 16 a tick). The
//!   sit is refused `place-no-ground`, not let through on the chair's old answer. (A creator's edit may not put a crate
//!   over a free place's stand point: `edit.free-place-blocked`.)
//! - **The stale no:** the creator removes the crate, with 24 such moves along the wall before it. The sit is never refused
//!   on the old answer, neither `place-no-ground` nor the place classes' `no-place-to-stand` (#9046): while those are
//!   judged again off the clock it is told `place-judging`, to ask again, and then it is accepted.
use super::*;

/// One block of the alcove, `name` in its batch: a box `half` (mm, x and z) round (x, z) mm on the open ground.
fn block(w: &Seeded, name: u64, (x, z): (i64, i64), (hx, hz): (i64, i64)) -> Op {
    let solid = Value::Array(
        [0, 0, hx, hz, 0, 0, 2_000, 5, 0]
            .iter()
            .map(|&v| int(v))
            .collect(),
    );
    Op::Place {
        name,
        kind: w.wall.clone(),
        parent: Ref::Node(w.ground),
        at: on_ground(w, x, z),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(import_eden::F_SOLIDS, Value::Array(vec![solid]))]),
    }
}

fn on_ground(w: &Seeded, x: i64, z: i64) -> Spot {
    Spot {
        slot: None,
        position: Vec3::new(x * 1000, 0, z * 1000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: w.ground,
            height: 0,
        },
    }
}

fn sit(w: &Seeded, chair: Id, sequence: u64, version: u64) -> Vec<u8> {
    let i = Intent {
        actor: Actor::Soul(w.souls[0]),
        verb: Name::new("eden:sit").unwrap(),
        target: Some(Target::Node(chair)),
        parameters: BTreeMap::new(),
        sequence,
        basis: basis(w.root.scope(), version),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    encode(&i.to_value()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn i9009_a_chair_shut_in_and_freed_is_answered_on_its_true_ground_before_its_turn() {
    let (text, fixture) = seat_world();
    let im = import_eden::load(&text).unwrap();
    let fixture = im.nodes[fixture];
    let source = im.tree.node(im.tree.handle(fixture).unwrap()).unwrap();
    let (kind, fields) = (source.kind().clone(), source.fields().clone());
    // Where the fixture chair stands, mm, its back to -z.
    let (cx, cz) = (25_000, 25_000);
    let d = scratch("i9009-asked");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &text, 1, (cx / 1000 + 6, cz / 1000 - 4), Some(&entries));
    let (c, actor) = creator(0xd9);
    static_creator(&w, c);
    let socket = d.join("s");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[actor, Actor::Soul(w.souls[0])]).await;
    let mut creator = sign_in(&url, &tokens[0]).await;
    let mut soul = sign_in(&url, &tokens[1]).await;

    // An alcove 8 m from the chair, 800 mm wide inside (the chair 440 mm), open to +z, with a crate in its opening: a
    // creator's edit may not cover a free place's stand point, so the chair is moved in, not the crate. Then 24 chairs
    // in two rows behind them, 8 a batch (an intent's frame holds 4 KiB), and a long wall far behind, which the 24 are
    // moved to face in each batch the Soul's ask follows: nobody can stand at their places there, so each costs every
    // body class's lookup (#8871), several ticks of judging before the chair's turn.
    let (ax, az) = (cx - 8_000, cz);
    let row = cz - 11_000;
    let ops = vec![
        block(&w, 1, (ax, az - 1_850), (2_000, 1_500)),
        block(&w, 2, (ax - 1_400, az + 1_660), (1_000, 2_000)),
        block(&w, 3, (ax + 1_400, az + 1_660), (1_000, 2_000)),
        block(&w, 4, (ax, az + 1_250), (380, 900)),
        block(&w, 5, (cx + 400, row + 1_250), (9_000, 900)),
    ];
    let (built, _) = send(&mut creator, edit_batch_intent(&w, actor, 1, 0, ops)).await;
    println!("#9009: the alcove and the crate: {built:?}");
    assert_eq!(built.kind, 1, "the creator's batch commits: {built:?}");
    let crate_ = built.names[&4];
    let mut version = built.version;
    let mut others = Vec::new();
    for b in 0..3_i64 {
        let ops = (0..8_i64)
            .map(|n| {
                let k = b * 8 + n;
                Op::Place {
                    name: 1 + n as u64,
                    kind: kind.clone(),
                    parent: Ref::Node(w.ground),
                    at: on_ground(
                        &w,
                        cx - 6_000 + (k % 12) * 1_000,
                        cz - 6_000 - (k / 12) * 1_500,
                    ),
                    audience: Audience::Everyone,
                    fields: fields.clone(),
                }
            })
            .collect();
        let (placed, _) = send(
            &mut creator,
            edit_batch_intent(&w, actor, 2 + b as u64, version, ops),
        )
        .await;
        assert_eq!(placed.kind, 1, "8 chairs commit: {placed:?}");
        others.extend((1..=8).map(|n| placed.names[&n]));
        version = placed.version;
    }
    // The chair the Soul asks for, made last: a batch puts its things' places in their turns by id, so its are behind
    // all 24 others'.
    let one = vec![Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(w.ground),
        at: on_ground(&w, ax, cz + 6_000),
        audience: Audience::Everyone,
        fields: fields.clone(),
    }];
    let (made, _) = send(&mut creator, edit_batch_intent(&w, actor, 5, version, one)).await;
    assert_eq!(made.kind, 1, "the chair asked for commits: {made:?}");
    let chair = made.names[&1];
    assert!(others.iter().all(|o| *o < chair), "made after the others");
    version = made.version;
    // The 24 chairs moved up to the long wall (`dx` along it), so their places are due again before the alcove chair's,
    // with no ground; then `last`.
    let moved = |dx: i64, last: Op| {
        let mut ops: Vec<Op> = others
            .iter()
            .enumerate()
            .map(|(k, t)| {
                let k = k as i64;
                Op::Move {
                    node: Ref::Node(*t),
                    at: on_ground(&w, cx - 8_000 + k * 700 + dx, row),
                }
            })
            .collect();
        ops.push(last);
        ops
    };

    // The stale yes: the chair moved into the alcove, the crate 178 mm before its front legs.
    let into = Op::Move {
        node: Ref::Node(chair),
        at: on_ground(&w, ax, az),
    };
    let (shut, _) = send(
        &mut creator,
        edit_batch_intent(&w, actor, 6, version, moved(0, into)),
    )
    .await;
    println!("#9009: the chair into the alcove: {shut:?}");
    assert_eq!(shut.kind, 1, "{shut:?}");
    let refused = send_ended(&mut soul, sit(&w, chair, 1, shut.version)).await;
    println!("#9009: a sit on the shut-in chair: {refused:?}");
    assert_eq!(refused.kind, 2, "refused: {refused:?}");
    assert_eq!(refused.reason, sim::slots::PLACE_NO_GROUND, "{refused:?}");

    // The stale no: the crate removed.
    let out = Op::Remove {
        node: Ref::Node(crate_),
    };
    let (freed, _) = send(
        &mut creator,
        edit_batch_intent(&w, actor, 7, shut.version, moved(100, out)),
    )
    .await;
    println!("#9009: the crate removed: {freed:?}");
    assert_eq!(freed.kind, 1, "{freed:?}");
    // Its ground is judged at once; the edit thread's judging of place classes (#7688, off the clock: a free-running
    // clock never waits for it) comes back a moment later. Until then the chair's listing as one no class can take
    // (`no-place-to-stand`, #7681) may be stale, and the sit is told so (#9046: `place-judging`). The Soul asks again,
    // as that refusal says, and is never refused on the chair's old answer.
    let mut sat = send_ended(&mut soul, sit(&w, chair, 2, freed.version)).await;
    println!("#9009: a sit on the freed chair: {sat:?}");
    for n in 0..40_u64 {
        if sat.kind == 1 {
            break;
        }
        assert_eq!(
            sat.reason,
            sim::slots::PLACE_JUDGING,
            "told to ask again while its place classes are judged, never refused on its old answer: {sat:?}"
        );
        assert!(sat.detail.contains("next: ask again"), "{sat:?}");
        tokio::time::sleep(Duration::from_millis(250)).await;
        sat = send_ended(&mut soul, sit(&w, chair, 3 + n, freed.version)).await;
        println!("#9009: asked again {n}: {} {}", sat.kind, sat.reason);
    }
    assert_eq!(sat.kind, 1, "sat on: {sat:?}");
}
