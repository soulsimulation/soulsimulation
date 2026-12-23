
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
