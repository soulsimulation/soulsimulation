
#[tokio::test(flavor = "multi_thread")]
async fn other_way_round() {
    let put = |place: &str, kind: &str| PUT.replace("PLACE", place).replace("KIND", kind);
    let desk = DESK
        .replace("PUT_page", &put("page", "test:book"))
        .replace("PUT_leaf", &put("leaf", "test:leaf"));
    let (book, leaf) = (thing("book", [460, 60, 320]), thing("leaf", [260, 60, 320]));
    let kinds = [("desk", desk.as_str()), ("book", book.as_str()), ("leaf", leaf.as_str())];
    let things = [
        ("desk", "test:desk", At::Ground(-30, 27)),
        ("one", "test:book", At::Ground(-30, 31)),
        ("mug", "eden:coffee_mug", At::Ground(-29, 31)),
        ("mug2", "eden:coffee_mug", At::Ground(-28, 31)),
    ];
    let mut r = room_of("other-way", &kinds, &things).await;
    r.done(0, "test:take", "one", &[]);
    r.done(0, "test:open", "desk", &[]);
    for m in ["mug", "mug2"] {
        r.done(0, "eden:take", m, &[]);
        r.done(0, "eden:walk", "desk", &[]);
        r.set_on(0, m, "desk");
        println!("OTHER-WAY {m} at {:?} parent is the desk: {} (the book lies at x 120 mm, 1000 mm high, 460 by 320, 60 high)", r.at(m), r.places()[m].0 == Some(r.made["desk"]));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn loose_blank() {
    let bench = shipped("wood_carving/wood_carving_bench.json");
    let blank = shipped("wood_carving/wooden_blank.json");
    let kinds = [("bench", bench.as_str()), ("blank", blank.as_str())];
    let things = [
        ("bench", "eden:wood_carving_bench", At::Ground(-30, 27)),
        ("blank", "eden:wooden_blank", At::In("bench", 0)),
    ];
    let mut r = room_of("loose-blank", &kinds, &things).await;
    r.done(0, "eden:take_blank", "bench", &[]);
    r.set_on(0, "blank", "bench");
    println!("LOOSE-BLANK set on the bench at {:?}, place {:?}", r.at("blank"), r.places()["blank"].1);
    for (verb, on) in [("eden:take", "blank"), ("eden:take_blank", "bench")] {
        let got = r.act(0, verb, on, &[]);
        println!("LOOSE-BLANK {verb}: {} {} {}", got.kind, got.reason, got.detail);
    }
}
