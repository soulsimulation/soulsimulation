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

/// Where the crate is held in these cases, 1.5 m from where it lay.
fn held_at() -> Vec3 {
    p(1_500_000, 8 * M)
}

/// [`Case::setup`] with a short third Soul, and no landing's judgment coming back ([`judged_again`]).
fn unjudged(tag: &str, more: impl FnOnce(&Path, String) -> String) -> Case {
    let mut c = Case::setup(tag, more, true);
    let held = no_judgment(&c);
    std::fs::write(&held, "").unwrap();
    restart_with(
        &mut c,
        &[("WORLDD_TEST_LANDING_HELD", held.to_str().unwrap())],
    );
    c
}

/// Soul 1 has left the world, and Soul 2 stood under the crate, so it went aside, down to beside where it was held, and
/// waits there for its landing's judgment. Soul 2 has gone round and sat down on a chair `chair` µm beside where it was
/// held, near that place, and stays; Soul 0, who still holds it, asks to leave. With `posts` low ones stand where it
/// was held and on the chair's far side, so there is no other place. The crew, and the place.
fn sits_down_beside(tag: &str, chair: i64, posts: bool) -> (Case, Id, Vec3) {
    let held = held_at();
    let on = |x: i64, z: i64| Vec3::new(held.x + x, 0, held.z + z);
    let mut c = unjudged(tag, |d, text| {
        let text = with_chair_at(d, &text, on(chair, 0), 90_000);
        let post = |name, x, z| (name, on(x, z), [40, 40], 300);
        let four = [
            post("posta", 0, 700_000),
            post("postb", 0, -700_000),
            post("postc", -500_000, 700_000),
            post("postd", -500_000, -700_000),
        ];
        with_boxes(d, text, if posts { &four } else { &[] })
    });
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(1_500_000, 0, 0));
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
    // Out on the far side, and round behind where Soul 1 stood: not through the room the crate needs.
    let [back, _] = sim::activity::carry::Load::of(&crate_entry())
        .unwrap()
        .places();
    let round = back.signum() * 3 * M;
    for (x, z) in [
        (-1_500_000, 0),
        (-1_500_000, round),
        (chair + 2 * M, round),
        (chair + 2 * M, 0),
    ] {
        c.walk(2, on(x, z));
    }
    let seat = c.nodes["chair"];
    let got = c.hands[2].act("eden:sit", seat, BTreeMap::new());
    assert_eq!(got.kind, 1, "Soul 2 sits down: {got:?}");
    assert_eq!(
        where_is(&c.w, c.nodes["crate"]).0,
        Some(crew),
        "not down yet"
    );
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
    assert!(
        distance(Vec3::new(at.x, 0, at.z), place) >= 100_000,
        "{at:?}"
    );
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
    assert!(sits(&c), "the one who sits stays");
}

/// With no other place the load stays held while the one sits there, and once they have gone it goes down to the first.
#[test]
fn i9665_the_first_place_is_used_once_it_is_clear_when_there_is_no_other() {
    let (mut c, crew, place) = sits_down_beside("sits-beside-posts", 1_500_000, true);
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
    assert!(
        distance(Vec3::new(at.x, 0, at.z), place) < 10_000,
        "{at:?}, not {place:?}"
    );
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
}

/// The world is killed while the load waits like that: it comes down after the start.
#[test]
fn i9665_a_load_stopped_beside_its_place_comes_down_after_a_restart() {
    let (mut c, crew, _) = sits_down_beside("sits-beside-restart", 1_600_000, false);
    let asked = c.hands[0].last.clone();
    // Soul 1 has left the world: no waiting until it stands ([`Case::restart`]).
    restart_with(&mut c, &[]);
    c.hands[0].send_bytes(asked);
    comes_down(&c, "crate", 20);
    let left = socket_end(&mut c.hands[0].s);
    assert_eq!(left.kind, 1, "the holder leaves: {left:?}");
    assert!(sits(&c), "the one who sits stays");
    assert_ne!(where_is(&c.w, c.nodes["crate"]).0, Some(crew));
}

/// Soul 2 goes out of the world, or comes into it anew.
fn goes_or_comes(c: &mut Case, verb: &str) {
    c.hands[2].send_to(verb, None, BTreeMap::new());
    let got = socket_end(&mut c.hands[2].s);
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
}

/// The crew sets the crate straight down where Souls arrive, and meanwhile one arrives there, under it. Only the
/// landing's own check sees it. It walks out, and the crate comes down. Before, it was refused every step for as long
/// as the load waited for it, and the load waited for as long as it stood there.
#[test]
fn i9665_one_who_arrives_under_a_load_set_straight_down_walks_out() {
    let mut c = unjudged("arrives-under", |_, text| text);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    // Where one arrives while nobody stands there; its body is a new one each time.
    let stands = |c: &Case| where_is(&c.w, body_of(&c.w, c.w.souls[2])).2;
    goes_or_comes(&mut c, "life:leave");
    goes_or_comes(&mut c, "life:join");
    let arrives = stands(&c);
    // In the world until the crate is there, well out of its way.
    c.walk(2, Vec3::new(arrives.x - 4 * M, 0, arrives.z));
    let from = middle_of(c.at(0), c.at(1));
    println!("one arrives at {arrives:?}, the crate is held at {from:?}");
    c.carry(Vec3::new(arrives.x - from.x, 0, arrives.z - from.z));
    let middle = middle_of(c.at(0), c.at(1));
    assert!(distance(middle, arrives) < 200_000, "held at {middle:?}");
    c.hands[1].send("carry:set-down", crew, BTreeMap::new());
    going_down(&c, crew);
    goes_or_comes(&mut c, "life:leave");
    goes_or_comes(&mut c, "life:join");
    let under = stands(&c);
    println!("it arrives at {under:?}");
    assert!(distance(under, arrives) < 50_000, "not under it");
    judged_again(&c);
    std::thread::sleep(Duration::from_secs(3));
    let parent = where_is(&c.w, c.nodes["crate"]).0;
    assert_eq!(parent, Some(crew), "the load waits for it");
    let out = Vec3::new(under.x + 3 * M, 0, under.z);
    c.walk(2, out);
    assert!(distance(c.at(2), out) < 100_000, "it is at {:?}", c.at(2));
    comes_down(&c, "crate", 20);
}
