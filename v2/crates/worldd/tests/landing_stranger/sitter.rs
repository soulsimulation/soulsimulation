// #9747: a crew's lift and set-down beside a Soul the world moves off the ground: onto its seat, through a doorway.

/// `text` with `more` put at the end of the facts' list `key`.
fn with_more(text: &str, more: &[(&str, String)]) -> String {
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, one) in more {
        let (_, json::Value::Arr(a)) = top.iter_mut().find(|(k, _)| k == key).unwrap() else {
            panic!("a list")
        };
        a.push(json::parse(one).unwrap());
    }
    f.to_json()
}

/// N2's test world with the crate, and a chair in the same square of the open ground (16 m), 8 m from it.
fn with_a_chair(d: &Path, text: String) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        root.join("seating/chair.json"),
        d.join("entries/chair.json"),
    )
    .unwrap();
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"core-chair@1"));
    with_more(
        &text,
        &[
            (
                "kinds",
                format!(
                    r#"{{"ref":"core-chair@1","hash":"{hash}","name":"core:chair","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#
                ),
            ),
            (
                "things",
                r#"{"id":"chair","def":"core-chair@1","ref":"core-chair@1","parent":null,"pose":[-44000,0,42000,0],"world":[-44000,0,42000,0],"scale_ppm":1000000,"name":"chair","solids":[[0,0,220,209,0,0,915,5,0]]}"#
                    .into(),
            ),
        ],
    )
}

/// Souls 0 and 1, with the load up, set it down and lift it in turn for twelve rounds. Each round Soul 2 begins a move
/// (`go`, answered at its end) and the crew acts a little later into it. The refusals.
fn up_and_down(c: &mut Case, crew: Id, step: u64, go: impl Fn(&mut Case, u64)) -> Vec<String> {
    let load = c.nodes["crate"];
    let (mut refused, mut up) = (Vec::new(), true);
    for k in 0..12 {
        go(c, k);
        std::thread::sleep(Duration::from_millis(step * (k + 1)));
        let (verb, with) = if up {
            ("carry:set-down", BTreeMap::new())
        } else {
            ("carry:lift", BTreeMap::from([(1, load.to_value())]))
        };
        let got = c.hands[usize::from(up)].act(verb, crew, with);
        println!("round {k}: {verb}: {} {}", got.kind, got.why);
        if got.kind == 1 {
            up = !up;
        } else {
            refused.push(format!("round {k}: {verb}: {}", got.why));
        }
        let moved = socket_end(&mut c.hands[2].s);
        assert_eq!(moved.kind, 1, "round {k}: Soul 2 gets there: {}", moved.why);
        c.settle();
    }
    refused
}

/// On main a lift or a set-down checked while the third Soul glides onto its chair, 8 m away, is refused `off-surface`:
/// its point then lies inside the walking clearance round the chair.
#[test]
fn i9747_a_crew_lifts_and_sets_down_while_a_soul_elsewhere_sits_down() {
    let mut c = Case::new_with("sitter", with_a_chair);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    let refused = up_and_down(&mut c, crew, 100, |c, k| {
        if k > 0 {
            c.hands[2].send_to("eden:rise", None, BTreeMap::new());
            let rose = socket_end(&mut c.hands[2].s);
            assert_eq!(rose.kind, 1, "round {k}: it rises: {}", rose.why);
        }
        c.walk(2, Vec3::new(-44 * M, 0, 43 * M));
        let chair = c.nodes["chair"];
        c.hands[2].send("eden:sit", chair, BTreeMap::new());
    });
    assert!(refused.is_empty(), "refused: {refused:#?}");
}

/// `(x, z)` µm in the frame of the test world's building, on the ground.
fn by_the_building(x: i64, z: i64) -> Vec3 {
    let at = replica::pose::Quat::from_yaw_mdeg(testworld::BUILDING_YAW_MDEG)
        .unwrap()
        .rotate(Vec3::new(x, 0, z))
        .unwrap();
    Vec3::new(testworld::BUILDING_X * 1000 + at.x, 0, at.z)
}

/// The same while the third Soul goes in and out of a house: the world carries it over the doorway, which is no ground.
#[test]
fn i9747_a_crew_lifts_and_sets_down_while_a_soul_elsewhere_goes_through_a_doorway() {
    // 3.5 m out from the wall with the back door, 3 m beside it: in the door's own square of the ground.
    let spot = by_the_building(11_500_000, -3 * M);
    let mut c = Case::new_with("doorway", |_, text| {
        let was = "[-36000,0,38000,0]";
        assert_eq!(text.matches(was).count(), 1, "the crate's place");
        text.replace(was, &format!("[{},0,{},0]", spot.x / 1000, spot.z / 1000))
    });
    let at = Vec3::new(spot.x / 1000 * 1000, 0, spot.z / 1000 * 1000);
    c.walk(2, by_the_building(9_800_000, 0));
    let crew = c.crew("crate", at, &crate_entry());
    let refused = up_and_down(&mut c, crew, 180, |c, k| {
        if k % 2 == 0 {
            let floor = c.nodes["building/floor-0"];
            c.hands[2].walk_to(floor, Vec3::new(6_200_000, 0, 0));
        } else {
            let ground = c.w.ground;
            c.hands[2].walk_to(ground, by_the_building(9_800_000, 0));
        }
    });
    assert!(refused.is_empty(), "refused: {refused:#?}");
}
