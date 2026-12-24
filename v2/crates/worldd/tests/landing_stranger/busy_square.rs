// #9914: how often a crew is told who is in the way of its load, in a square with people in it.

/// How long people walk through the square.
const BUSY: Duration = Duration::from_secs(20);

/// Every event `name` of `crew` (its field 1) since part `first`, with its world time.
fn said_on(c: &Case, first: usize, crew: Id, name: &str) -> Vec<(i64, replica::effects::Event)> {
    logged(&c.w)[first..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten().map(|v| (e.envelope.at, v.clone())))
        .filter(|(_, v)| v.name.as_str() == name && v.fields.get(&1) == Some(&crew.to_value()))
        .collect()
}

/// Two carry a crate and one of them asks to leave with a low body under it, so the load is kept held (each of the two
/// is sent every `souls:set-down-waiting` of their crew). Two others, low ones too, walk to and fro under it: the crew
/// is told of the one who stands there and not of each that passes. One of them stays: it is told once more. All go: the
/// load comes down. (People of ordinary height do not get under a load held in the hands.)
#[test]
fn i9914_who_walks_through_under_a_kept_load_is_not_told_and_who_stays_is() {
    let mut c = Case::setup_souls("square", |_, text| text, 5, &[2, 3, 4], &[]);
    let crew = c.crew("crate", p(0, 8 * M), &crate_entry());
    c.carry(Vec3::new(4 * M, 0, 0));
    let middle = middle_of(c.at(0), c.at(1));
    // Souls 3 and 4 each on a line of its own under the load, from one side of it to the other.
    let side = |k: usize, walks: usize| {
        let x = [-5 * M / 2, 5 * M / 2][walks % 2];
        Vec3::new(middle.x + x, 0, middle.z + [650_000, -650_000][k - 3])
    };
    for k in [3, 4] {
        c.walk(k, side(k, 0));
    }
    c.walk(2, middle);
    let first = logged(&c.w).len();
    c.hands[1].send("activity:leave", crew, BTreeMap::new());
    told_it_waits(&mut c, 1, 5);
    let (end, mut walks) = (Instant::now() + BUSY, 0);
    while Instant::now() < end {
        walks += 1;
        for k in [3, 4] {
            c.hands[k].walk_to(c.w.ground, side(k, walks));
        }
        for k in [3, 4] {
            let got = socket_end(&mut c.hands[k].s);
            assert_eq!(got.kind, 1, "Soul {k} walks through: {}", got.why);
        }
    }
    assert_eq!(where_is(&c.w, c.nodes["crate"]).0, Some(crew), "held");
    let words = said_on(&c, first, crew, "souls:set-down-waiting").len();
    println!("K9914 {walks} walks each by two in {} s: {words} words", BUSY.as_secs());
    assert!(walks >= 4, "SETUP: a busy square: {walks}");
    let first = logged(&c.w).len();
    c.walk(3, Vec3::new(middle.x, 0, middle.z + 650_000));
    std::thread::sleep(Duration::from_secs(5));
    let more = said_on(&c, first, crew, "souls:set-down-waiting");
    println!("K9914 one of them stays for 5 s: {} more", more.len());
    let stays = body_of(&c.w, c.w.souls[3]).to_value();
    let last = more.last().and_then(|(_, e)| e.fields.get(&5));
    assert!(
        matches!(last, Some(Value::Array(who)) if who.contains(&stays)),
        "the one that stays is named: {last:?}"
    );
    for (k, z) in [(3, 650_000), (2, 0)] {
        c.hands[k].walk_to(c.w.ground, Vec3::new(middle.x + 3 * M, 0, middle.z + z));
    }
    let from = answers::now();
    comes_down(&c, "crate", 20);
    let down = said_on(&c, first, crew, "souls:carry-set-down");
    let at = down.first().expect("the crew is told that it goes down").0;
    println!("K9914 told {} ms after the last of them set off", (at - from) / 1000);
    let got = socket_end(&mut c.hands[1].s);
    assert_eq!(got.kind, 1, "the leave is done: {got:?}");
    assert!(words <= 3, "{words} words of one who stands there");
    assert!(more.len() <= 2, "{} words of one who came to stay", more.len());
}
