//! #11559: a chair a creator tips over is no seat, in a served world: nobody sits down on it, the refusal says why and
//! what to do, and one that is set upright again is sat on. The rule reads the thing's turn, never its kind.
use super::*;

fn stood(w: &Seeded, x: i64, z: i64, orientation: Quat) -> Spot {
    Spot {
        slot: None,
        position: Vec3::new(x * 1000, 0, z * 1000),
        orientation,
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
async fn i11559_a_chair_tipped_over_is_sat_on_only_once_it_is_upright_again() {
    let (text, fixture) = seat_world();
    let im = import_eden::load(&text).unwrap();
    let source = im
        .tree
        .node(im.tree.handle(im.nodes[fixture]).unwrap())
        .unwrap();
    let (kind, fields) = (source.kind().clone(), source.fields().clone());
    let d = scratch("i11559-overturned");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &text, 1, (31, 21), Some(&entries));
    let (c, actor) = creator(0xd9);
    static_creator(&w, c);
    let socket = d.join("s");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[actor, Actor::Soul(w.souls[0])]).await;
    let mut creator = sign_in(&url, &tokens[0]).await;
    let mut soul = sign_in(&url, &tokens[1]).await;

    // A second chair of the fixture's kind, lying on its side from the start.
    let half = 759_250_125;
    let side = Quat::new(half, 0, 0, half).unwrap();
    let (x, z) = (28_000, 21_000);
    let one = vec![Op::Place {
        name: 1,
        kind,
        parent: Ref::Node(w.ground),
        at: stood(&w, x, z, side),
        audience: Audience::Everyone,
        fields,
    }];
    let (made, _) = send(&mut creator, edit_batch_intent(&w, actor, 1, 0, one)).await;
    assert_eq!(made.kind, 1, "a chair may lie on its side: {made:?}");
    let chair = made.names[&1];
    let refused = send_ended(&mut soul, sit(&w, chair, 1, made.version)).await;
    println!("#11559: a sit on the chair on its side: {refused:?}");
    assert_eq!(refused.kind, 2, "refused: {refused:?}");
    assert_eq!(refused.reason, sim::slots::PLACE_OVERTURNED, "{refused:?}");
    assert!(
        refused.detail.contains("next: ask for a place on"),
        "{refused:?}"
    );

    // Upright, with a lean of 5 degrees left: a seat again. Its place classes are judged off the clock, so it may be
    // told to ask again first (#9046).
    let lean = Quat::new(1_072_719_860, 0, 0, 46_835_961).unwrap();
    let up = vec![Op::Move {
        node: Ref::Node(chair),
        at: stood(&w, x, z, lean),
    }];
    let (stands, _) = send(
        &mut creator,
        edit_batch_intent(&w, actor, 2, made.version, up),
    )
    .await;
    assert_eq!(stands.kind, 1, "{stands:?}");
    let mut sat = send_ended(&mut soul, sit(&w, chair, 2, stands.version)).await;
    for n in 0..40_u64 {
        if sat.kind == 1 {
            break;
        }
        assert_eq!(sat.reason, sim::slots::PLACE_JUDGING, "{sat:?}");
        tokio::time::sleep(Duration::from_millis(250)).await;
        sat = send_ended(&mut soul, sit(&w, chair, 3 + n, stands.version)).await;
    }
    assert_eq!(sat.kind, 1, "sat on: {sat:?}");
}
