//! Served, #9948: a second cup set on a table stands beside the first, and beside a book that lies in its place there.
//! #10338: so does one put next to the first, by the word a Soul says for it.
//! An act that puts down what it makes (a loaf cut in four, a sheet cut in two) is never refused for the things that
//! stand about, nor is a hand of cards dealt among them.
use super::named_things::{At, Room, room_of};

/// A made-up desk with one place for a book in the middle of its top.
const DESK: &str = r#"{ "format": "souls-entry/1", "kind": "test:desk", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "slots": { "page": { "admits": "thing", "kinds": ["test:book"], "most": 1, "at_mm": [0, 750, 0],
    "stand": "writer" } },
  "points": { "writer": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [1400, 750, 700], "solids_mm": [[0, 0, 700, 350, 0, 0, 750]] } }"#;
const BOOK: &str = r#"{ "format": "souls-entry/1", "kind": "test:book", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true }, "geometry": { "bounds_mm": [460, 60, 320] } }"#;
/// Wide enough to leave no place beside it, and low enough (under `place::FLAT`) to have no boxes: one walks over it,
/// and only its stated size tells that nothing goes down in it.
const TUB: &str = r#"{ "format": "souls-entry/1", "kind": "test:tub", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true }, "geometry": { "bounds_mm": [2100, 200, 2100] } }"#;

fn shipped(file: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::read_to_string(root.join(file)).unwrap()
}

/// How far apart two things of one holder stand on the plan, mm.
fn apart(r: &Room, a: &str, b: &str) -> [i64; 2] {
    let (a, b) = (r.at(a), r.at(b));
    [(a.x - b.x).abs() / 1000, (a.z - b.z).abs() / 1000]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_cup_stands_beside_the_first_and_beside_a_book_in_its_place() {
    let kinds = [("desk", DESK), ("book", BOOK)];
    let things = [
        ("desk", "test:desk", At::Ground(-30, 27)),
        ("bare", "test:desk", At::Ground(-26, 27)),
        ("book", "test:book", At::In("desk", 0)),
        ("one", "eden:coffee_mug", At::Ground(-30, 31)),
        ("two", "eden:coffee_mug", At::Ground(-29, 31)),
        ("three", "eden:coffee_mug", At::Ground(-28, 31)),
    ];
    let mut r = room_of("second-cup", &kinds, &things).await;
    for (cup, desk, x) in [
        ("one", "bare", -26),
        ("two", "bare", -26),
        ("three", "desk", -30),
    ] {
        r.done(0, "eden:take", cup, &[]);
        r.walk(0, x, 28);
        r.set_on(0, cup, desk);
        assert_eq!(r.at(cup).y, 750_000, "{cup} on the top");
    }
    // A mug is 130 mm wide and 90 deep.
    let [x, z] = apart(&r, "one", "two");
    assert!(x >= 90 || z >= 90, "one mug in the other: ({x}, {z}) mm");
    let [x, z] = apart(&r, "three", "book");
    assert!(
        x >= 230 + 45 || z >= 160 + 45,
        "a mug in the book: ({x}, {z}) mm"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cup_put_next_to_one_on_a_table_stands_on_the_table() {
    let kinds = [("desk", DESK), ("book", BOOK)];
    let things = [
        ("desk", "test:desk", At::Ground(-30, 27)),
        ("book", "test:book", At::In("desk", 0)),
        ("one", "eden:coffee_mug", At::Ground(-30, 31)),
        ("two", "eden:coffee_mug", At::Ground(-29, 31)),
        ("three", "eden:coffee_mug", At::Ground(-28, 31)),
        ("loose", "eden:coffee_mug", At::Ground(-26, 28)),
        ("four", "eden:coffee_mug", At::Ground(-27, 31)),
    ];
    let mut r = room_of("next-to-cup", &kinds, &things).await;
    for (cup, word, by) in [
        ("one", "on", "desk"),
        ("two", "next_to", "one"),
        ("three", "next_to", "book"),
    ] {
        r.done(0, "eden:take", cup, &[]);
        r.walk(0, -30, 28);
        r.set_by(0, cup, word, by);
        assert_eq!(r.at(cup).y, 750_000, "{cup} {word} {by}: on the desk");
    }
    let [x, z] = apart(&r, "one", "two");
    assert!(x >= 90 || z >= 90, "one mug in the other: ({x}, {z}) mm");
    // Beside one on the ground: on the ground.
    r.done(0, "eden:take", "four", &[]);
    r.walk(0, -27, 28);
    r.set_by(0, "four", "next_to", "loose");
    assert!(r.at("four").y.abs() < 100_000, "{:?}", r.at("four"));
}

/// The shipped sawhorse has three places on its top: the first at one end, the second in the middle. What is put next to
/// a mug lying loose in the middle, and next to one put in the first place, stands on the same top, clear of all there.
#[tokio::test(flavor = "multi_thread")]
async fn a_cup_put_next_to_one_in_a_place_or_loose_in_one_stands_on_the_same_top() {
    let sawhorse = shipped("furniture/sawhorse.json");
    let kinds = [("sawhorse", sawhorse.as_str())];
    let things = [
        ("sawhorse", "eden:sawhorse", At::Ground(-30, 27)),
        ("loose", "eden:coffee_mug", At::Ground(-29, 31)),
        ("placed", "eden:coffee_mug", At::Ground(-31, 31)),
        ("one", "eden:coffee_mug", At::Ground(-31, 30)),
        ("two", "eden:coffee_mug", At::Ground(-29, 30)),
        ("last", "eden:coffee_mug", At::Ground(-28, 30)),
    ];
    let mut r = room_of("next-to-placed", &kinds, &things).await;
    r.done(0, "eden:take", "loose", &[]);
    r.done(0, "eden:walk", "sawhorse", &[]);
    r.set_on(0, "loose", "sawhorse");
    r.walk(0, -30, 30);
    r.done(0, "eden:take", "placed", &[]);
    r.done(0, "eden:put_on", "sawhorse", &[]);
    assert_eq!(r.at("placed").x, -625_000, "in the first place");
    for (cup, by) in [("one", "loose"), ("two", "placed")] {
        r.walk(0, -30, 30);
        r.done(0, "eden:take", cup, &[]);
        r.done(0, "eden:walk", "sawhorse", &[]);
        r.set_by(0, cup, "next_to", by);
        assert_eq!(r.places()[cup].0, Some(r.made["sawhorse"]), "{cup}");
        assert_eq!(r.at(cup).y, r.at("loose").y, "{cup} next to {by}");
    }
    let mugs = ["loose", "placed", "one", "two"];
    for (n, a) in mugs.iter().enumerate() {
        for b in &mugs[n + 1..] {
            let [x, z] = apart(&r, a, b);
            assert!(x >= 90 || z >= 90, "{a} in {b}: ({x}, {z}) mm");
        }
    }
    // The place in the middle has something loose in it: a mug put on goes to the one still free.
    r.walk(0, -30, 30);
    r.done(0, "eden:take", "last", &[]);
    r.done(0, "eden:put_on", "sawhorse", &[]);
    assert_eq!(r.at("last").x, 625_000, "in the last place");
}

/// A made-up frame that holds a beam as the shipped bay does, with no posts to be put up first.
const FRAME: &str = r#"{ "format": "souls-entry/1", "kind": "test:frame", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "slots": { "beam_high_l": { "admits": "thing", "kinds": ["mars:rack_beam"], "most": 1, "at_mm": [-572, 863, 0] } },
  "geometry": { "bounds_mm": [1219, 2438, 2972] } }"#;

/// What a place is made for has things put on the ground by it, as before: the shipped beam in a frame and the shipped
/// guitar in its stand.
#[tokio::test(flavor = "multi_thread")]
async fn a_cup_put_next_to_a_thing_in_a_place_made_for_it_stands_on_the_ground() {
    let files = [
        ("beam", "construction/rack_beam.json"),
        ("stand", "music/guitar_stand.json"),
        ("guitar", "music/guitar.json"),
    ];
    let kinds = files.map(|(name, file)| (name, shipped(file)));
    let mut kinds: Vec<_> = kinds.iter().map(|(n, e)| (*n, e.as_str())).collect();
    kinds.push(("frame", FRAME));
    let things = [
        ("frame", "test:frame", At::Ground(-24, 27)),
        ("beam", "mars:rack_beam", At::In("frame", 0)),
        ("stand", "eden:guitar_stand", At::Ground(-32, 27)),
        ("guitar", "eden:guitar", At::In("stand", 0)),
        ("one", "eden:coffee_mug", At::Ground(-30, 31)),
        ("two", "eden:coffee_mug", At::Ground(-29, 31)),
    ];
    let mut r = room_of("next-to-seated", &kinds, &things).await;
    for (cup, by, x) in [("one", "guitar", -32), ("two", "beam", -25)] {
        r.done(0, "eden:take", cup, &[]);
        r.walk(0, x, 28);
        r.set_by(0, cup, "next_to", by);
        let holder = r.places()[cup].0;
        assert_ne!(holder, Some(r.made["frame"]), "{cup} next to the {by}");
        assert_ne!(holder, Some(r.made["stand"]), "{cup} next to the {by}");
        assert!(r.at(cup).y.abs() < 100_000, "{cup}: {:?}", r.at(cup));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_act_makes_comes_down_among_things_that_leave_no_room() {
    let files = [
        ("loaf", "food/loaf.json"),
        ("quarter", "food/loaf_quarter.json"),
        ("half", "food/loaf_half.json"),
        ("sheet", "paper_cutting/cutting_sheet.json"),
        ("paper_half", "paper_cutting/paper_half.json"),
        ("paper_quarter", "paper_cutting/paper_quarter.json"),
        ("paper_rest", "paper_cutting/paper_three_quarter.json"),
        ("cards", "games/card_table.json"),
        ("hand", "games/table_hand.json"),
    ];
    let texts = files.map(|(name, file)| (name, shipped(file)));
    let mut kinds: Vec<(&str, &str)> = texts.iter().map(|(n, t)| (*n, t.as_str())).collect();
    kinds.push(("tub", TUB));
    let mut things = vec![
        ("loaf", "eden:loaf", At::Ground(-30, 31)),
        ("sheet", "eden:cutting_sheet", At::Ground(-29, 31)),
        ("cards", "eden:card_table", At::Ground(-24, 31)),
    ];
    let names = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
        "s", "t", "u", "v", "w", "x", "y",
    ];
    for (n, name) in (0i64..).zip(names) {
        things.push((
            name,
            "test:tub",
            At::Ground(-34 + 2 * (n % 5), 27 + 2 * (n / 5)),
        ));
    }
    let mut r = room_of("among-tubs", &kinds, &things).await;
    r.done(0, "eden:quarter", "loaf", &[]);
    r.done(0, "eden:cut_half", "sheet", &[]);
    r.done(0, "eden:sit_in", "cards", &[]);
    r.done(0, "eden:draw_a_hand", "cards", &[]);
}

/// The construction and carpentry entries, by file name.
fn building() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut out = Vec::new();
    for family in ["construction", "carpentry"] {
        for f in std::fs::read_dir(root.join(family)).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_some_and(|x| x == "json") {
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                out.push((name, std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out
}

/// The shade site's own boxes as the world holds them, and where a mug put next to `by` goes, µm in the ground.
async fn mug_by(tag: &str, parts: &[(&'static str, &str, At)], by: &str) {
    let all = building();
    let kinds: Vec<(&str, &str)> = all.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let mut things = vec![
        ("mug", "eden:coffee_mug", At::Ground(-28, 29)),
        ("site", "mars:shade_site", At::Ground(-26, 30)),
    ];
    for (name, kind, at) in parts {
        let at = match at {
            At::Ground(x, z) => At::Ground(*x, *z),
            At::In(on, k) => At::In(on, *k),
        };
        things.push((*name, *kind, at));
    }
    let mut r = room_of(tag, &kinds, &things).await;
    println!("{tag}: the site's boxes {:?}", r.boxes("site"));
    r.done(1, "eden:take", "mug", &[]);
    r.set_by(1, "mug", "next_to", by);
    println!("{tag}: the mug by the {by} at {:?}, in {:?}", r.at("mug"), r.places()["mug"]);
    assert_eq!(r.at("mug").y, 0, "{tag}");
}

#[tokio::test(flavor = "multi_thread")]
async fn shade_mug_by_the_site() {
    mug_by("shade-mug-site", &[], "site").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shade_mug_by_the_cloth_alone() {
    let parts = [("cloth", "mars:shade_cloth", At::In("site", 4))];
    mug_by("shade-mug-cloth", &parts, "cloth").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shade_mug_by_the_cloth_of_a_whole_shade() {
    let parts = [
        ("bent_a", "mars:timber_bent", At::In("site", 0)),
        ("bent_b", "mars:timber_bent", At::In("site", 1)),
        ("rail_l", "mars:timber_rail", At::In("site", 2)),
        ("rail_r", "mars:timber_rail", At::In("site", 3)),
        ("cloth", "mars:shade_cloth", At::In("site", 4)),
    ];
    mug_by("shade-mug-whole", &parts, "cloth").await;
}
