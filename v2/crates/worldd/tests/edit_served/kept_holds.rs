//! #7773: what a restart does to a crew's hold on a part. Each test builds an ordinary hold by Souls' intents on
//! the test clock, kills the world, serves it again as a prompt restart finds it, and compares before and after: the
//! holds, the holders, their membership links, the kept count (`sim::structure::F_KEPT`), each holder's feet and the
//! part's place. The rule: after a restart each hold is as it was, or the log says by name why it is not; and a part
//! that needs its holder is never left in its place held by nobody.
//!
//! Most cases run on an assembly that is not a rack, a timber shade (a rail on two bents' posts), and on a rack bay.
use super::*;
use replica::activity::{F_KEPT, F_MEMBERS};
use replica::world_model::show;
use sim::activity::CLAIMS_NOT_RESTORED;

/// Crew `.0`'s hold as the world's own log has it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Hold {
    part: Id,
    /// The part's parent, its slot there and its place on the ground.
    place: (Option<Id>, Option<u64>, Vec3),
    /// Each member the crew's node names: its role, its body, its membership link.
    members: Vec<(String, Id, Id)>,
    /// The bodies the tree's membership links name.
    linked: std::collections::BTreeSet<Id>,
    kept: u64,
}

fn hold(w: &Seeded, crew: Id) -> Option<Hold> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let h = t.handle(crew)?;
    let n = t.node(h).unwrap();
    let part = match n.parent() {
        Some(p) if p != w.ground => p,
        _ => t
            .children(h)
            .unwrap_or(&[])
            .iter()
            .filter_map(|c| t.node(*c))
            .find(|c| c.slot() == Some(sim::activity::carry::SLOT))?
            .id(),
    };
    Some(Hold {
        part,
        place: place_in(t, w.ground, part),
        members: Node::from_fields(n.fields())
            .expect("the crew's node reads")
            .members
            .iter()
            .map(|m| (m.role.as_str().to_owned(), m.body, m.link))
            .collect(),
        linked: t
            .links_at(crew)
            .iter()
            .filter(|e| t.ty(e).as_str() == replica::activity::MEMBER)
            .map(|e| e.other)
            .collect(),
        kept: match n.fields().get(&F_KEPT) {
            Some(Value::Uint(k)) => *k,
            _ => 0,
        },
    })
}

/// The one crew holding the seated part `part`.
fn crew_at(w: &Seeded, part: Id) -> Id {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let crews: Vec<Id> = t
        .children(t.handle(part).unwrap())
        .unwrap_or(&[])
        .iter()
        .filter_map(|h| t.node(*h))
        .filter(|n| n.kind().as_str().starts_with("mars:carry_activity@"))
        .map(|n| n.id())
        .collect();
    assert_eq!(crews.len(), 1, "SETUP: one crew on the part");
    crews[0]
}

/// What the log says from part `from` on that names `crew`: each event's name and the names among its fields.
fn told(w: &Seeded, from: usize, crew: Id) -> Vec<(String, Vec<String>)> {
    let id = crew.to_value();
    logged(w)[from..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.fields.values().any(|v| *v == id))
        .map(|ev| {
            let texts = ev.fields.values().filter_map(|v| match v {
                Value::Text(t) => Some(t.as_str().to_owned()),
                _ => None,
            });
            (ev.name.as_str().to_owned(), texts.collect())
        })
        .collect()
}

/// Whether `said` names why a hold ended, or why it goes on otherwise than before.
fn reasoned(said: &[(String, Vec<String>)]) -> bool {
    said.iter().any(|(name, texts)| {
        matches!(
            name.as_str(),
            "souls:carry-set-down"
                | "souls:hold-kept"
                | "souls:activity-ended"
                | "souls:set-down-waiting"
        ) && !texts.is_empty()
    })
}

/// Who took each member out of `crew` from part `from` of the log on.
fn left(w: &Seeded, from: usize, crew: Id) -> Vec<(Actor, replica::effects::Cause)> {
    logged(w)[from..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .filter(|e| {
            e.envelope.node == crew
                && e.events
                    .iter()
                    .flatten()
                    .any(|v| v.name.as_str() == "souls:activity-left")
        })
        .map(|e| (e.envelope.actor, e.envelope.cause))
        .collect()
}

/// Whether `said` holds an event `name` with the reason a member's claims were not taken back.
fn unclaimed_word(said: &[(String, Vec<String>)], name: &str) -> bool {
    said.iter()
        .any(|(n, texts)| n == name && texts.iter().any(|t| t == CLAIMS_NOT_RESTORED))
}

/// A world stopped with `crews` holding, and what was true then.
pub(super) struct Stopped {
    tick: i64,
    from: usize,
    holds: Vec<(Id, Hold)>,
    feet: BTreeMap<Id, Vec3>,
}

pub(super) fn stop(y: &mut Yard, crews: &[Id]) -> Stopped {
    let tick = world_tick(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let holds: Vec<(Id, Hold)> = crews
        .iter()
        .map(|c| {
            (
                *c,
                hold(&y.w, *c).expect("SETUP: a hold before the restart"),
            )
        })
        .collect();
    let feet = holds
        .iter()
        .flat_map(|(_, h)| h.linked.iter())
        .map(|b| (*b, body_at(&y.w, *b)))
        .collect();
    Stopped {
        tick,
        from: logged(&y.w).len(),
        holds,
        feet,
    }
}

/// The stopped world served again, every Soul connected again. What it said as it started of activities.
pub(super) fn start(y: &mut Yard, s: &Stopped) -> Vec<String> {
    CLOCKS.lock().unwrap().remove(&y.w.dir);
    y._s = super::super::member_part::restart_on_time(&y.w, s.tick);
    let mut said = Vec::new();
    loop {
        let l =
            y._s.lines
                .recv_timeout(Duration::from_secs(120))
                .expect("listening");
        let of_holds = ["not restored", "did not leave", "resume-", "left out"];
        if of_holds.iter().any(|o| l.contains(o)) {
            println!("K7773 start: {l}");
            said.push(l.clone());
        }
        if l.starts_with("listening ") {
            break;
        }
    }
    let socket = y.w.dir.with_file_name("r");
    for h in &mut y.hands {
        let mut again = Hand::new(&socket, &y.w, h.soul);
        again.sequence = h.sequence;
        again.crew = h.crew;
        *h = again;
    }
    said
}

/// Compares each hold of `s` with the world as it is, some seconds after its restart, and prints both. Returns what
/// broke the rule.
fn compare(y: &Yard, s: &Stopped, what: &str) -> Vec<String> {
    // The first ticks end what could not be restored; five seconds show what stays so.
    pass(&y.w, Duration::from_secs(5));
    for l in y._s.lines.try_iter().filter(|l| l.starts_with("worldd:")) {
        println!("K7773 {what}: world: {l}");
    }
    let mut wrong = Vec::new();
    for (k, (crew, before)) in s.holds.iter().enumerate() {
        let after = hold(&y.w, *crew);
        let said = told(&y.w, s.from, *crew);
        println!("K7773 {what}: hold {k} before {before:?}");
        println!("K7773 {what}: hold {k} after  {after:?}");
        println!("K7773 {what}: hold {k} the log says {said:?}");
        if after.as_ref() != Some(before) && !reasoned(&said) {
            wrong.push(format!(
                "hold {k} is not as it was and the log names no reason"
            ));
        }
        let place = where_is(&y.w, before.part);
        let crews = crews_on(&y.w, before.part).0;
        let joints = joints_at(&y.w, before.part);
        println!("K7773 {what}: hold {k} part {place:?}, {crews} crew(s) on it, {joints} joint(s)");
        if before.place.0 != Some(*crew) && place.0 == before.place.0 && crews == 0 && joints == 0 {
            wrong.push(format!(
                "hold {k}'s part stands in its place held by nobody and joined to nothing"
            ));
        }
        for b in &before.linked {
            let (was, now) = (s.feet[b], body_at(&y.w, *b));
            if was != now {
                println!("K7773 {what}: hold {k} a holder's feet {was:?} then {now:?}");
                if after.as_ref() == Some(before) {
                    wrong.push(format!("hold {k} is as it was but a holder moved"));
                }
            }
        }
    }
    wrong
}

/// Soul `k`, in no crew, is sent to the very point holder `body` stands on: the holder stays where it is and the
/// stranger ends at least a holder's room from it. Returns what broke that.
fn sent_onto(y: &mut Yard, k: usize, body: Id, what: &str) -> Vec<String> {
    let at = body_at(&y.w, body);
    let g = y.w.ground;
    y.hands[k].walk_to(g, at);
    let got = socket_end(&mut y.hands[k].s);
    pass(&y.w, Duration::from_secs(2));
    let (now, me) = (
        body_at(&y.w, body),
        body_at(&y.w, body_of(&y.w, y.w.souls[k])),
    );
    let gap = ((now.x - me.x) as f64).hypot((now.z - me.z) as f64) as i64;
    println!(
        "K7773 {what}: sent onto a holder: {got:?}; it ends {gap} um from the holder, which stood at {at:?} and is at {now:?}"
    );
    let mut wrong = Vec::new();
    if now != at {
        wrong.push("the holder was moved off where it holds".to_owned());
    }
    if gap < sim::spots::HOLDER_ROOM {
        wrong.push(format!(
            "the stranger ended {gap} um from the holder, inside its room"
        ));
    }
    wrong
}

/// Soul `k`, a holder in `crew`, asks to walk 1.5 m from its part's middle. What its walk is answered, and how far it
/// went (um).
fn walks_off(y: &mut Yard, crew: Id, k: usize, what: &str) -> (Got, i64) {
    let body = body_of(&y.w, y.w.souls[k]);
    let middle = hold(&y.w, crew).expect("a hold").place.2;
    let at = body_at(&y.w, body);
    let (dx, dz) = ((at.x - middle.x) as f64, (at.z - middle.z) as f64);
    let d = dx.hypot(dz).max(1.0);
    let to = Vec3 {
        x: at.x + (dx / d * 1_500_000.0) as i64,
        y: at.y,
        z: at.z + (dz / d * 1_500_000.0) as i64,
    };
    let ground = y.w.ground;
    y.hands[k].walk_to(ground, to);
    let got = socket_end(&mut y.hands[k].s);
    pass(&y.w, Duration::from_secs(3));
    let now = body_at(&y.w, body);
    let went = ((now.x - at.x) as f64).hypot((now.z - at.z) as f64) as i64;
    println!("K7773 {what}: {crew:?}'s holder asks to walk off: {got:?}; it went {went} um");
    (got, went)
}

fn names(shade: bool) -> [&'static str; 2] {
    if shade {
        ["timber-bent-1", "timber-bent-2"]
    } else {
        ["deck-frame-1", "deck-frame-2"]
    }
}

/// The supports' two crews, each holding its one part in its place.
fn holders(y: &Yard, shade: bool) -> [Id; 2] {
    names(shade).map(|n| crew_at(&y.w, y.id(n)))
}

/// Souls 1 and 6 take the stock where it lies, as a crew, and stand holding it.
fn taken(y: &mut Yard, shade: bool, stock: Id) -> (Id, [i64; 2]) {
    let ends = if shade {
        let entry = json::parse(include_str!(
            "../../../../../content/kinds/carpentry/timber_rail.json"
        ))
        .unwrap();
        sim::activity::carry::Load::of(&entry)
            .unwrap()
            .places()
            .map(|p| p / 1000)
    } else {
        [-1_780, 1_780]
    };
    y.walk(
        &[(0, (-4_000, ends[0])), (5, (-4_000, ends[1]))],
        "to the stock's ends",
    );
    let c = y.crew(0, &[5]);
    y.ok(0, "part:take", c, Yard::part(stock), "stock taken");
    pass(&y.w, Duration::from_secs(3));
    assert_eq!(where_is(&y.w, stock).0, Some(c), "SETUP: it rides its crew");
    (c, ends)
}

/// The stock carried beside its seat by its crew, which stands there.
fn beside(y: &mut Yard, shade: bool, ends: [i64; 2]) {
    let out = if shade { -1_750 } else { -1_072 };
    y.walk(
        &[(0, (out, ends[0])), (5, (out, ends[1]))],
        "carried beside its seat",
    );
    pass(&y.w, Duration::from_secs(1));
}

fn none_wrong(wrong: Vec<String>, what: &str) {
    println!("K7773 {what}: wrong: {wrong:?}");
    assert!(wrong.is_empty(), "{what}: {wrong:?}");
}

/// Two crews each holding one part that stands only while held.
fn two_crews(tag: &str, shade: bool) {
    let (mut y, ..) = supported(tag, shade);
    let crews = holders(&y, shade);
    let s = stop(&mut y, &crews);
    let said = start(&mut y, &s);
    let mut wrong = compare(&y, &s, tag);
    if !said.is_empty() {
        wrong.push(format!("at the start: {said:?}"));
    }
    let holder = s.holds[0].1.members[0].1;
    wrong.extend(sent_onto(&mut y, 6, holder, tag));
    none_wrong(wrong, tag);
}

#[test]
fn i7773_two_crews_each_holding_a_shades_bent_hold_them_after_a_restart() {
    two_crews("k7773-2s", true);
}

#[test]
fn i7773_two_crews_each_holding_a_bays_frame_hold_them_after_a_restart() {
    two_crews("k7773-2r", false);
}

/// A crew walking with its load when the world stops: the load is set down, the world says why, the crew is whole, and
/// the two crews holding the supports hold them. With `spoiled`, the first carrier's claims are not taken back: the
/// load goes down all the same, and then that one alone is let go, by the world and by name.
fn mid_carry(tag: &str, shade: bool, spoiled: bool) {
    let (mut y, _, stock, _) = supported(tag, shade);
    let [a, b] = holders(&y, shade);
    let (c, ends) = taken(&mut y, shade, stock);
    let from = body_at(&y.w, body_of(&y.w, y.w.souls[0]));
    let g = y.w.ground;
    let out = if shade { -1_750 } else { -1_072 };
    for (k, z) in [(0, ends[0]), (5, ends[1])] {
        let p = y.at(out, z);
        y.hands[k].walk_to(g, p);
    }
    pass(&y.w, Duration::from_millis(900));
    let mut s = stop(&mut y, &[a, b, c]);
    let now = body_at(&y.w, body_of(&y.w, y.w.souls[0]));
    let goal = y.at(out, ends[0]);
    println!("K7773 {tag}: stopped with the front at {now:?}, from {from:?} to {goal:?}");
    assert!(
        (now.x - from.x).abs() > 200_000 && (goal.x - now.x).abs() > 200_000,
        "SETUP: the crew is on its way"
    );
    if spoiled {
        spoil(&y.w, &mut s, c);
    }
    let said = start(&mut y, &s);
    assert_eq!(
        said.iter().any(|l| l.contains("role-unknown")),
        spoiled,
        "SETUP: {said:?}"
    );
    let mut wrong = compare(&y, &s, tag);
    let (place, crew) = (where_is(&y.w, stock), tree_members(&y.w, c));
    println!("K7773 {tag}: the load after {place:?}; its crew's members {crew:?}");
    if place.0 != Some(g) || place.2.y != 0 {
        wrong.push(format!("the load is not at rest on the ground: {place:?}"));
    }
    if crew != Some(if spoiled { 1 } else { 2 }) {
        wrong.push(format!("the crew's members after: {crew:?}"));
    }
    let (word, by) = (told(&y.w, s.from, c), left(&y.w, s.from, c));
    let at = |name: &str| word.iter().position(|(n, _)| n == name);
    let expected = if spoiled {
        vec![(Actor::World, replica::effects::Cause::World)]
    } else {
        Vec::new()
    };
    if by != expected {
        wrong.push(format!("who took the members out: {by:?}"));
    }
    if spoiled
        && (!unclaimed_word(&word, "souls:activity-ended")
            || at("souls:carry-set-down") > at("souls:activity-ended"))
    {
        wrong.push(format!(
            "one is not let go by name after the set-down: {word:?}"
        ));
    }
    none_wrong(wrong, tag);
}

#[test]
fn i7773_a_crew_walking_with_a_shades_rail_sets_it_down_by_name_after_a_restart() {
    mid_carry("k7773-cs", true, false);
}

#[test]
fn i7773_a_crew_walking_with_a_shades_rail_and_a_claim_not_taken_back_sets_it_down_first() {
    mid_carry("k7773-xs", true, true);
}

#[test]
fn i7773_a_crew_walking_with_a_bays_beam_sets_it_down_by_name_after_a_restart() {
    mid_carry("k7773-cr", false, false);
}

#[test]
fn i7773_a_crew_walking_with_a_bays_beam_and_a_claim_not_taken_back_sets_it_down_first() {
    mid_carry("k7773-xr", false, true);
}

/// A crew standing with the rail beside the seat where it will join two bents, before it asks for the join.
#[test]
fn i7773_a_crew_standing_with_a_rail_for_a_join_is_answered_for_after_a_restart() {
    let tag = "k7773-js";
    let (mut y, _, stock, _) = supported(tag, true);
    let [a, b] = holders(&y, true);
    let (c, ends) = taken(&mut y, true, stock);
    beside(&mut y, true, ends);
    let s = stop(&mut y, &[a, b, c]);
    start(&mut y, &s);
    none_wrong(compare(&y, &s, tag), tag);
}

/// A yard with the rail in its place, joined to both bents: the rail, and the crews holding bent 1, bent 2 and the rail.
fn joined(tag: &str) -> (Yard, Id, [Id; 3]) {
    let (mut y, site, stock, slot) = supported(tag, true);
    let [a, b] = holders(&y, true);
    let (c, ends) = taken(&mut y, true, stock);
    beside(&mut y, true, ends);
    let into = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);
    y.ok(0, "part:put", c, into, "seated");
    pass(&y.w, Duration::from_secs(3));
    assert_eq!(joints_at(&y.w, stock), 2, "SETUP: joined to both bents");
    (y, stock, [a, b, c])
}

/// Those of `crews` that hold a part now: a crew whose part is joined to what holds it up lets go of it. At least the
/// two bents' are.
fn holding(y: &Yard, crews: &[Id], tag: &str) -> Vec<Id> {
    let now: Vec<Id> = crews
        .iter()
        .copied()
        .filter(|k| hold(&y.w, *k).is_some())
        .collect();
    println!("K7773 {tag}: holds before the stop {now:?} of {crews:?}");
    assert!(now.len() >= 2, "SETUP: the bents are held");
    now
}

/// The rail in its place and joined to both bents, the bents' crews still holding them.
#[test]
fn i7773_crews_holding_bents_a_rail_is_joined_to_hold_them_after_a_restart() {
    let tag = "k7773-jh";
    let (mut y, stock, [a, b, c]) = joined(tag);
    let crews = holding(&y, &[a, b, c], tag);
    let s = stop(&mut y, &crews);
    let said = start(&mut y, &s);
    let mut wrong = compare(&y, &s, tag);
    if joints_at(&y.w, stock) != 2 {
        wrong.push("the rail is not joined to both bents".to_owned());
    }
    if !said.is_empty() {
        wrong.push(format!("at the start: {said:?}"));
    }
    none_wrong(wrong, tag);
}

/// A bent whose only holder has left the world with the rail joined to it: its hold is kept on its crew's node, with no
/// member. The other bent's holder stays.
#[test]
fn i7773_a_kept_hold_whose_member_has_left_is_kept_after_a_restart() {
    let tag = "k7773-kl";
    let (mut y, _, [a, b, c]) = joined(tag);
    y.hands[1].send_to(answers::LEAVE, None, BTreeMap::new());
    let got = socket_end(&mut y.hands[1].s);
    assert_eq!(got.kind, 1, "SETUP: the holder leaves the world: {got:?}");
    pass(&y.w, Duration::from_secs(5));
    let kept = hold(&y.w, a);
    println!("K7773 {tag}: after the holder left {kept:?}");
    let kept = kept.expect("SETUP: the hold is kept");
    assert!(
        kept.kept > 0 && kept.linked.is_empty(),
        "SETUP: a kept hold with no member: {kept:?}"
    );
    let crews = holding(&y, &[a, b, c], tag);
    let s = stop(&mut y, &crews);
    let said = start(&mut y, &s);
    let mut wrong = compare(&y, &s, tag);
    if !said.is_empty() {
        wrong.push(format!("at the start: {said:?}"));
    }
    none_wrong(wrong, tag);
}

/// Crew `crew`'s first member's role in the stopped world's log changed to one its kind does not have: a store another
/// build wrote. The crew's claims cannot all be taken back at the next start (`role-unknown`).
fn claims_spoiled(w: &Seeded, crew: Id) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let Value::Array(mut ms) =
        t.node(t.handle(crew).unwrap()).unwrap().fields()[&F_MEMBERS].clone()
    else {
        panic!("members")
    };
    let Value::Array(m) = &mut ms[0] else {
        panic!("a member")
    };
    m[0] = Value::Text(Name::new("test:gone").unwrap());
    plant(w, &[crew], F_MEMBERS, Value::Array(ms));
}

/// [`claims_spoiled`] on `crew`, what was true before the start read again: the planted role is not a change the
/// restart made.
fn spoil(w: &Seeded, s: &mut Stopped, crew: Id) {
    claims_spoiled(w, crew);
    s.from = logged(w).len();
    for (c, h) in &mut s.holds {
        *h = hold(w, *c).expect("SETUP: a hold before the restart");
    }
}

/// The ticks from the first part logged after `from` to the one a member left `crew` in.
fn ticks_to_leave(w: &Seeded, from: usize, crew: Id) -> Option<u64> {
    let log = logged(w);
    let tick = |p: &replica::effects::Part| match p.rest.get(&answers::TICK) {
        Some(Value::Uint(t)) => Some(*t),
        _ => None,
    };
    let left = log[from..].iter().find(|p| {
        p.effects.iter().any(|e| {
            e.envelope.node == crew
                && e.events
                    .iter()
                    .flatten()
                    .any(|v| v.name.as_str() == "souls:activity-left")
        })
    })?;
    Some(tick(left)? - log[from..].iter().find_map(tick)?)
}

/// One of two holds cannot take its first holder's claims back: that one is let go by the world with the reason, or,
/// where the part stands only by it, holds on and is named with the same reason; every other holder stays, the part is
/// never left standing held by nobody, and the other hold is as it was.
fn unclaimed(tag: &str, shade: bool) {
    let (mut y, ..) = supported(tag, shade);
    let crews = holders(&y, shade);
    let mut s = stop(&mut y, &crews);
    spoil(&y.w, &mut s, crews[1]);
    let said = start(&mut y, &s);
    assert!(
        said.iter().any(|l| l.contains("role-unknown")),
        "SETUP: its claims are not taken back: {said:?}"
    );
    let mut wrong = compare(&y, &s, tag);
    let before = &s.holds[1].1;
    let first = before.members[0].1;
    let by = left(&y.w, s.from, crews[1]);
    let word = told(&y.w, s.from, crews[1]);
    let after = hold(&y.w, crews[1]).expect("the part is still held");
    println!("K7773 {tag}: taken out by {by:?}");
    let mut stay = before.linked.clone();
    if before.linked.len() == 1 {
        // Held by one alone, letting go would drop it.
        if !by.is_empty() || !unclaimed_word(&word, "souls:hold-kept") {
            wrong.push(format!("the last holder is not named: {by:?} {word:?}"));
        }
    } else {
        stay.remove(&first);
        if by != [(Actor::World, replica::effects::Cause::World)]
            || !unclaimed_word(&word, "souls:activity-ended")
        {
            wrong.push(format!("one is not let go by name: {by:?} {word:?}"));
        }
        // The part has another holder, so the one without its claims is bound to it for these ticks only.
        let ticks = ticks_to_leave(&y.w, s.from, crews[1]).expect("a leave after the restart");
        println!("K7773 {tag}: let go {ticks} ticks after the first one logged since the restart");
        if ticks > 2 {
            wrong.push(format!("bound {ticks} ticks beside another holder"));
        }
    }
    if after.linked != stay {
        wrong.push(format!("the holders after: {:?}", after.linked));
    }
    // One that holds with no claim keeps a holder's room all the same.
    let holder = *after.linked.first().expect("a holder");
    wrong.extend(sent_onto(&mut y, 6, holder, tag));
    none_wrong(wrong, tag);
}

#[test]
fn i7773_a_hold_on_a_shades_bent_whose_claims_are_not_taken_back_is_released_by_name() {
    unclaimed("k7773-us", true);
}

#[test]
fn i7773_a_hold_on_a_bays_frame_whose_claims_are_not_taken_back_is_released_by_name() {
    unclaimed("k7773-ur", false);
}

/// Two bents, each held by one Soul whose claims do not come back. Neither can walk off or begin another act: the
/// refusal says why and what it can do. One is let go by the world once another Soul joins, its part still held; the
/// other's lay-down is taken as its crew's step.
#[test]
fn i7773_a_last_holder_with_no_claims_is_bound_to_its_part_until_it_is_relieved() {
    let tag = "k7773-lh";
    let (mut y, ..) = supported(tag, true);
    let crews = holders(&y, true);
    let mut s = stop(&mut y, &crews);
    for c in crews {
        spoil(&y.w, &mut s, c);
    }
    start(&mut y, &s);
    let mut wrong = compare(&y, &s, tag);
    // Souls 2 and 4 hold bents 1 and 2.
    let kind = pinned_activity(&y.w, "mars:carry_activity");
    for (k, crew) in [(1, crews[0]), (3, crews[1])] {
        let body = body_of(&y.w, y.w.souls[k]);
        let part = hold(&y.w, crew).expect("held").part;
        assert_eq!(hold(&y.w, crew).unwrap().linked, [body].into());
        let (walk, went) = walks_off(&mut y, crew, k, tag);
        let ground = y.w.ground;
        let p = BTreeMap::from([(1, kind.clone())]);
        let other = y.act(k, "activity:propose", ground, p, "another act");
        for got in [walk, other] {
            let ways = [
                format!("part:unseat {} {}", show(crew), show(part)),
                format!("activity:join {}", show(crew)),
            ];
            if got.reason != "in-a-crew" || ways.iter().any(|w| !got.detail.contains(w)) {
                wrong.push(format!("Soul {} is not bound: {got:?}", k + 1));
            }
        }
        if went != 0 {
            wrong.push(format!("Soul {} went {went} um", k + 1));
        }
        assert_eq!(hold(&y.w, crew).expect("held").linked, [body].into());
    }
    // Relieved: Soul 3 joins crew 1, and the world lets Soul 2 go.
    let from = logged(&y.w).len();
    y.walk(&[(2, (-1_350, -1_500))], "beside the other post");
    y.ok(
        2,
        "activity:join",
        crews[0],
        BTreeMap::new(),
        "relief joins",
    );
    pass(&y.w, Duration::from_secs(3));
    let after = hold(&y.w, crews[0]).expect("the part is still held");
    let relief = body_of(&y.w, y.w.souls[2]);
    let by = left(&y.w, from, crews[0]);
    println!("K7773 {tag}: relieved: {after:?}, let go by {by:?}");
    if after.linked != [relief].into() || by != [(Actor::World, replica::effects::Cause::World)] {
        wrong.push(format!("not relieved: {after:?} {by:?}"));
    }
    y.walk(&[(1, (2_500, -4_500))], "the relieved Soul walks off");
    // Soul 4's lay-down is taken as its crew's step. This site has no side clear for it, and that is its answer.
    let part = hold(&y.w, crews[1]).expect("held").part;
    let laid = y.act(3, "part:unseat", crews[1], Yard::part(part), "laid down");
    assert_eq!((laid.kind, laid.reason.as_str()), (2, "laydown.no-room"));
    let stays = body_of(&y.w, y.w.souls[3]);
    assert_eq!(
        hold(&y.w, crews[1]).expect("held").linked,
        [stays].into(),
        "and it holds on"
    );
    none_wrong(wrong, tag);
}

#[path = "holder_there.rs"]
mod holder_there;

#[path = "kept_share.rs"]
mod kept_share;
