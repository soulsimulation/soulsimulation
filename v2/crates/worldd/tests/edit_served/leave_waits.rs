//! #9563: two leaves of one crew wait at once while who is in the way of its part changes: each says who, and is told
//! that its wait is over by its own step alone.
use super::*;
use std::collections::BTreeSet;

/// One `souls:member-waiting` on a crew: why, the body in the way, and whose leaves wait.
#[derive(Debug, PartialEq)]
struct Word(String, Option<Id>, BTreeSet<Id>);

fn word(why: &str, body: Option<Id>, leaving: &[Id]) -> Word {
    Word(why.to_owned(), body, leaving.iter().copied().collect())
}

/// Each `souls:member-waiting` the log holds on crew `crew`, in order.
fn words(w: &Seeded, crew: Id) -> Vec<Word> {
    let read = |v: &Value| replica::effects::read_id(v).ok();
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:member-waiting")
        .filter(|ev| ev.fields[&1] == crew.to_value())
        .map(|ev| {
            let why = match &ev.fields[&2] {
                Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
                other => panic!("a reason: {other:?}"),
            };
            let leaving = match ev.fields.get(&9) {
                Some(Value::Array(who)) => who.iter().filter_map(read).collect(),
                _ => BTreeSet::new(),
            };
            Word(why, ev.fields.get(&5).and_then(read), leaving)
        })
        .collect()
}

/// The words on `crew` once there are `n` of them, at most 20 s of world time on.
fn once(w: &Seeded, crew: Id, n: usize) -> Vec<Word> {
    let from = world_tick(w);
    loop {
        let said = words(w, crew);
        if said.len() >= n {
            return said;
        }
        let waited = world_since(w, from);
        assert!(waited < Duration::from_secs(20), "{n} words: {said:?}");
        pass(w, Duration::from_millis(100));
    }
}

/// Souls 2 and 3 hold frame 1 in its slot and lower it toward Souls 1 and 6, who stand one behind the other where it
/// comes down; both holders ask to leave as it turns. It stops at Soul 1, then, once that one is gone, at Soul 6, who
/// stays until it is stopped held.
#[test]
fn i9563_two_leaves_of_a_crew_wait_at_once_and_each_is_told_who_is_in_the_way_until_its_own_goes_on()
 {
    let mut y = Yard::serve("i9563", 6);
    let [hold, _] = y.frames_held();
    let frame = y.id("deck-frame-1");
    y.walk(
        &[(0, (0, -2_948)), (5, (0, -4_048))],
        "one behind the other where frame 1 comes down",
    );
    let [near, a, b, far] = [0, 1, 2, 5].map(|k| body_of(&y.w, y.w.souls[k]));
    let toward = y.at(0, -1_448 - 4_000);
    let from = logged_all(&y.w).len();
    println!("K9563 foot at {:?}", y.at(0, -1_448));
    let toward = Value::Array(vec![int(toward.x), int(0), int(toward.z)]);
    let p = BTreeMap::from([(3, toward)]);
    y.ok(1, "part:lower", hold, p, "frame 1 lowered toward them");
    for k in [1, 2] {
        y.hands[k].send("activity:leave", hold, BTreeMap::new());
    }
    let arc = "raise.arc-blocked";
    let said = once(&y.w, hold, 1);
    pass(&y.w, Duration::from_secs(4));
    println!("K9563 --- all still");
    tell(&y.w, hold, &[near, a, b, far], from);
    let mark = logged_all(&y.w).len();
    y.walk(&[(0, (-2_500, -2_948))], "Soul 1 walks clear");
    pass(&y.w, Duration::from_secs(18));
    println!("K9563 --- Soul 1 went");
    tell(&y.w, hold, &[near, a, b, far], mark);
    let mark = logged_all(&y.w).len();
    y.walk(&[(5, (-2_500, -4_048))], "Soul 6 walks clear");
    pass(&y.w, Duration::from_secs(10));
    println!("K9563 --- Soul 6 went");
    tell(&y.w, hold, &[near, a, b, far], mark);
    println!("K9563 stopped at Soul 1: {said:?}");
    assert_eq!(
        said,
        [word(arc, Some(near), &[a, b])],
        "why both wait, once"
    );

    // 2: another body in the way under the same reason.
    y.walk(&[(0, (-2_500, -2_948))], "Soul 1 walks clear");
    let said = once(&y.w, hold, 2);
    println!("K9563 stopped at Soul 6: {said:?}");
    assert_eq!(
        said[1..],
        [word(arc, Some(far), &[a, b])],
        "who is in the way now"
    );

    // 1: the body is stated by the check that refuses the lowering of a part stopped held.
    let lower = "raise.lower-blocked";
    once(&y.w, hold, 3);
    pass(&y.w, Duration::from_secs(12));
    let said = words(&y.w, hold).split_off(2);
    println!("K9563 stopped held over Soul 6: {said:?}");
    assert!(
        said.iter().all(|s| (&*s.0, s.1) == (lower, Some(far))),
        "each word has the one in the way: {said:?}"
    );
    assert_eq!(said.last().unwrap().2, BTreeSet::from([a, b]), "both wait");
    assert!(said.len() <= 2, "no stream of words: {said:?}");
    let so_far = 2 + said.len();

    // 3: the first leave's own lowering goes on; the second's leave is still kept.
    y.walk(&[(5, (-2_500, -4_048))], "Soul 6 walks clear");
    for k in [1, 2] {
        let got = socket_end(&mut y.hands[k].s);
        assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    }
    let said = words(&y.w, hold).split_off(so_far);
    println!("K9563 laid down: {said:?}");
    assert_eq!(
        said,
        [word("", None, &[a])],
        "over for the one whose step it was"
    );
    assert_eq!(where_is(&y.w, frame).0, Some(y.w.ground), "frame 1 lies");
    assert_eq!(tree_members(&y.w, hold), None, "nobody is left in the crew");
}

/// TRIAL: what the log says of the crew's track and where each stood.
fn tell(w: &Seeded, crew: Id, bodies: &[Id], from: usize) {
    let mut n = 0;
    for p in &logged_all(w)[from..] {
        let tick = match p.rest.get(&answers::TICK) {
            Some(Value::Uint(t)) => *t,
            _ => 0,
        };
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            n += 1;
            if n % 6 == 0 {
                for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(k) = bodies.iter().position(|b| *b == id) {
                        let at = pose.position;
                        println!("K9563 {tick} {} at {} {} {}", ["near", "a", "b", "far"][k], at.x / 1000, at.y / 1000, at.z / 1000);
                    }
                }
            }
        }
        for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            let name = ev.name.as_str();
            if ev.fields.get(&1) != Some(&crew.to_value()) {
                continue;
            }
            let who = |v: &Value| replica::effects::read_id(v).ok().and_then(|id| bodies.iter().position(|b| *b == id)).map(|k| ["near", "a", "b", "far"][k]);
            let f: Vec<_> = (2..=9).filter_map(|k| ev.fields.get(&k).map(|v| (k, v))).map(|(k, v)| match v {
                Value::Text(t) => format!("{k}={}", t.as_str()),
                Value::Bytes(b) => format!("{k}={}", String::from_utf8_lossy(b)),
                Value::Array(a) if who(v).is_none() => format!("{k}={:?}", a.iter().map(who).collect::<Vec<_>>()),
                v => format!("{k}={:?}", who(v)),
            }).collect();
            if name != "souls:carry-grips" {
                println!("K9563 {tick} {name} {}", f.join(" "));
            }
        }
    }
}
