// #9747: a crew's lift and set-down beside a Soul going to its seat.

/// N2's test world with the crate, and a chair in the same square of the open ground (16 m), 8 m from it.
fn with_a_chair(d: &Path, text: String) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        root.join("seating/chair.json"),
        d.join("entries/chair.json"),
    )
    .unwrap();
    let mut f = json::parse(&text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        let more = match key.as_str() {
            "kinds" => format!(
                r#"{{"ref":"core-chair@1","hash":"{}","name":"core:chair","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#,
                replica::encode::to_hex(&replica::ids::sha256(b"core-chair@1"))
            ),
            "things" => r#"{"id":"chair","def":"core-chair@1","ref":"core-chair@1","parent":null,"pose":[-44000,0,42000,0],"world":[-44000,0,42000,0],"scale_ppm":1000000,"name":"chair","solids":[[0,0,220,209,0,0,915,5,0]]}"#
                .into(),
            _ => continue,
        };
        let json::Value::Arr(a) = value else {
            panic!("a list")
        };
        a.push(json::parse(&more).unwrap());
    }
    f.to_json()
}

/// Two Souls lift the crate and set it down while a third sits down on a chair 8 m away, each round a little later into
/// its sit. On main a lift or a set-down checked while the sitter glides onto its seat is refused `off-surface`, for the
/// sitter's point inside the walking clearance round its chair.
#[test]
fn i9747_a_crew_lifts_and_sets_down_while_a_soul_elsewhere_sits_down() {
    let mut c = Case::new_with("sitter", with_a_chair);
    let load = crate_entry();
    let crew = c.crew("crate", p(0, 8 * M), &load);
    let chair = c.nodes["chair"];
    let node = c.nodes["crate"];
    let sitter = body_of(&c.w, c.w.souls[2]);
    let (mut refused, mut seated) = (Vec::new(), 0);
    let mut up = true;
    for k in 0..12u64 {
        c.walk(2, Vec3::new(-44 * M, 0, 43 * M));
        c.hands[2].send("eden:sit", chair, BTreeMap::new());
        std::thread::sleep(Duration::from_millis(100 + 100 * k));
        let (verb, with) = if up {
            ("carry:set-down", BTreeMap::new())
        } else {
            ("carry:lift", BTreeMap::from([(1, node.to_value())]))
        };
        let got = c.hands[usize::from(up)].act(verb, crew, with);
        println!("round {k}: {verb}: {} {}", got.kind, got.why);
        if got.kind == 1 {
            up = !up;
        } else {
            refused.push(format!("round {k}: {verb}: {}", got.why));
        }
        let sat = socket_end(&mut c.hands[2].s);
        println!("round {k}: sit: {} {}", sat.kind, sat.why);
        seated += usize::from(sat.kind == 1);
        c.settle();
        c.hands[2].send_to("eden:rise", None, BTreeMap::new());
        let rose = socket_end(&mut c.hands[2].s);
        assert_eq!(rose.kind, 1, "round {k}: it rises: {}", rose.why);
    }
    assert_eq!(seated, 12, "the sitter sat each time");
    assert!(refused.is_empty(), "refused beside {}: {refused:#?}", replica::world_model::show(sitter));
}
