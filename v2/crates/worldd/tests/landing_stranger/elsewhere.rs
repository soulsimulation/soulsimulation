// #9665: somebody sits down beside the place a load is going down to, and stays there.

/// `text`'s world with a chair at `at` (the open ground's frame, µm), its front turned `yaw` (mdeg) from +z.
fn with_chair_at(d: &Path, text: &str, at: Vec3, yaw: i64) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = d.join("entries/chair.json");
    std::fs::copy(root.join("seating/chair.json"), entry).unwrap();
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"core-chair@1"));
    let pose = format!("[{},0,{},{yaw}]", at.x / 1000, at.z / 1000);
    let more = [
        (
            "kinds",
            format!(
                r#"{{"ref":"core-chair@1","hash":"{hash}","name":"core:chair","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#
            ),
        ),
        (
            "things",
            format!(
                r#"{{"id":"chair","def":"core-chair@1","ref":"core-chair@1","parent":null,"pose":{pose},"world":{pose},"scale_ppm":1000000,"name":"chair","solids":[[0,0,220,209,0,0,915,5,0]]}}"#
            ),
        ),
    ];
    let mut f = json::parse(text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, one) in more {
        let (_, json::Value::Arr(a)) = top.iter_mut().find(|(k, _)| k == key).unwrap() else {
            panic!("a list")
        };
        a.push(json::parse(&one).unwrap());
    }
    f.to_json()
}

/// Where the crate is held in these cases.
fn held_at() -> Vec3 {
    p(100_000, 8 * M)
}

/// Soul 1 has left the world, and Soul 2 stood under the crate, so it went aside, down to beside where it was held, and
/// waits there for its landing's judgment. Soul 2 has sat down on a chair `chair` µm beside where it was held, near
/// that place, and Soul 0, who still holds it, asks to leave. With `wall` one stands on the crate's other side. The
/// crew, and the place.
fn sits_down_beside(tag: &str, chair: i64, wall: bool) -> (Case, Id, Vec3) {
    let held = held_at();
    let on = |x: i64| Vec3::new(held.x + x, 0, held.z);
    let mut c = Case::setup(
        tag,
        |d, text| {
            let text = with_chair_at(d, &text, on(chair), 90_000);
            let boxes = [("wall", on(-650_000), [50, 900], 2000)];
            with_boxes(d, text, &boxes[..usize::from(wall)])
        },
        true,
    );
    let judged = no_judgment(&c);
    std::fs::write(&judged, "").unwrap();
    restart_with(&mut c, &[("WORLDD_TEST_LANDING_HELD", judged.to_str().unwrap())]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(100_000, 0, 0));
    let middle = middle_of(c.at(0), c.at(1));
    assert!(distance(middle, held) < 60_000, "held at {middle:?}");
    c.walk(2, middle);
    c.hands[1].send_to("life:leave", None, BTreeMap::new());
    let got = socket_end(&mut c.hands[1].s);
    assert_eq!(got.kind, 1, "{got:?}");
    going_down(&c, crew);
    let to = place_beside(&c, crew);
    println!("held at {middle:?}, goes down {to:?} beside");
    assert!(to.x > 0, "on the chair's side");
    let seat = c.nodes["chair"];
    let got = c.hands[2].act("eden:sit", seat, BTreeMap::new());
    assert_eq!(got.kind, 1, "Soul 2 sits down: {got:?}");
    assert_eq!(where_is(&c.w, c.nodes["crate"]).0, Some(crew), "not down yet");
    c.hands[0].send("activity:leave", crew, BTreeMap::new());
    let place = Vec3::new(middle.x + to.x, 0, middle.z + to.z);
    (c, crew, place)
}

/// Whether Soul 2 sits on the chair.
fn sits(c: &Case) -> bool {
    where_is(&c.w, body_of(&c.w, c.w.souls[2])).0 == Some(c.nodes["chair"])
}

/// The load goes to another place, and its last holder leaves; the one who sits is not moved. Before, the load hung
/// beside the first place, and the holder's leave waited, for as long as the other sat there.
#[test]
fn i9665_a_load_looks_for_another_place_when_somebody_sits_down_beside_its_own() {
    let (mut c, _, place) = sits_down_beside("sits-beside", 1_600_000, false);
    judged_again(&c);
    comes_down(&c, "crate", 20);
    let at = where_is(&c.w, c.nodes["crate"]).2;
    println!("it lies at {at:?}, not at {place:?}");
    assert!(distance(Vec3::new(at.x, 0, at.z), place) >= 100_000, "{at:?}");
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
    assert!(sits(&c), "the one who sits stays");
}

/// With a wall on the other side there is no other place: the load stays held while the one sits there, and once it has
/// gone the load goes down to the first place.
#[test]
fn i9665_the_first_place_is_used_once_it_is_clear_when_there_is_no_other() {
    let (mut c, crew, place) = sits_down_beside("sits-beside-wall", 1_350_000, true);
    judged_again(&c);
    std::thread::sleep(Duration::from_secs(5));
    let (parent, _, hangs) = where_is(&c.w, c.nodes["crate"]);
    assert_eq!(parent, Some(crew), "it is held: {hangs:?}");
    c.hands[2].send_to("eden:rise", None, BTreeMap::new());
    let rose = socket_end(&mut c.hands[2].s);
    assert_eq!(rose.kind, 1, "{rose:?}");
    c.walk(2, Vec3::new(place.x + 4 * M, 0, place.z));
    comes_down(&c, "crate", 20);
    let at = where_is(&c.w, c.nodes["crate"]).2;
    assert!(distance(Vec3::new(at.x, 0, at.z), place) < 10_000, "{at:?}, not {place:?}");
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
}

/// The world is killed while the load waits like that: it comes down after the start.
#[test]
fn i9665_a_load_stopped_beside_its_place_comes_down_after_a_restart() {
    let (mut c, crew, _) = sits_down_beside("sits-beside-restart", 1_600_000, false);
    let asked = c.hands[0].last.clone();
    c.restart();
    c.hands[0].send_bytes(asked);
    comes_down(&c, "crate", 20);
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
    assert!(sits(&c), "the one who sits stays");
    assert_ne!(where_is(&c.w, c.nodes["crate"]).0, Some(crew));
}

/// The crew sets the crate straight down in front of a chair Soul 2 sits on, and Soul 2 gets up meanwhile, onto the
/// ground the crate cuts off as it comes to rest. Only the landing's own check sees it there. It walks out, and the crate comes down.
/// Before, it was refused every step for as long as the load waited for it.
#[test]
fn i9665_one_who_gets_up_under_a_load_set_straight_down_walks_out() {
    let held = held_at();
    // The chair's front, 509 mm from its middle, is where one who gets up stands: 150 mm off the crate's side.
    let seat = Vec3::new(held.x + 300_000 + 150_000 + 509_000, 0, held.z);
    let mut c = Case::setup(
        "gets-up-under",
        |d, text| with_chair_at(d, &text, seat, -90_000),
        true,
    );
    let judged = no_judgment(&c);
    std::fs::write(&judged, "").unwrap();
    restart_with(&mut c, &[("WORLDD_TEST_LANDING_HELD", judged.to_str().unwrap())]);
    let chair = c.nodes["chair"];
    let got = c.hands[2].act("eden:sit", chair, BTreeMap::new());
    assert_eq!(got.kind, 1, "Soul 2 sits down: {got:?}");
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(100_000, 0, 0));
    c.hands[1].send("carry:set-down", crew, BTreeMap::new());
    going_down(&c, crew);
    c.hands[2].send_to("eden:rise", None, BTreeMap::new());
    let rose = socket_end(&mut c.hands[2].s);
    assert_eq!(rose.kind, 1, "{rose:?}");
    let stands = c.at(2);
    println!("it stands at {stands:?}, the crate is held at {held:?}");
    judged_again(&c);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(where_is(&c.w, c.nodes["crate"]).0, Some(crew), "the load waits for it");
    let first = logged(&c.w).len();
    c.walk(2, Vec3::new(stands.x, 0, stands.z + 3 * M));
    comes_down(&c, "crate", 20);
    println!("nearest {}", nearest(&c, first, [300_000, M], axes_of(&c.w, c.nodes["crate"])));
}
