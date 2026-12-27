//! #11442: a locked gate keeps out whoever may not undo its lock, and nobody in: the walkers' map, the gate's record and
//! what the one kept out is told.

use super::borders::{MIDDLE, OUTSIDE, RING};
use super::passing::{BEFORE, IN_SIDE, LOCKED, OPENS, RUNG, TICK, Walk, gate_of, gate_with};
use super::*;
use replica::world_model::{End, show};
use sim::links::locks::DOOR_LOCKED;

/// A bigger ring round the first, its gate before the first one's.
const ROUND: [[i64; 2]; 5] = [
    [-72_000, 48_000],
    [-48_000, 48_000],
    [-48_000, 72_000],
    [-72_000, 72_000],
    [-72_000, 48_000],
];
const OUT: [i64; 2] = [-60_000, 78_000];

const LINKS: &str = r#""links":{"owner":{"n":1,"from":"soul","most":1,"audience":{"rule":"everyone"}},"keeper":{"n":2,"from":"soul","most":1,"audience":{"rule":"everyone"}}},"#;

/// A gate whose lock `who` undoes, if they meet `needs` too.
fn gate(who: &str, needs: &str) -> Vec<u8> {
    let undo = format!(
        r#","unlock":{{"who":{who},"starts":"act","needs":[{{"need":"state","field":"bolted","is":true}}{needs}],"effects":[{{"change":"set","field":"bolted","to":false,"event":"unlocked"}}]}}"#
    );
    gate_with(LINKS, &undo)
}

const OWNER: &str = r#"{"link":"owner"}"#;

/// Soul `n` tied to the gate by `ty`.
fn tie(w: &mut Walk, link: u64, ty: &str, n: u64) -> Id {
    let link = Id::new(Scope([0x71; 16]), link).unwrap();
    w.change(vec![Change::Link {
        link,
        ty: Name::new(ty).unwrap(),
        ends: [Walk::who(n), w.gate],
        owner: End::Second,
        audience: Audience::Everyone,
    }]);
    link
}

/// Soul 1's gate, locked.
fn owned() -> Walk {
    let mut w = Walk::with(gate(OWNER, ""));
    tie(&mut w, 1, "souls:owns", 1);
    w.set(LOCKED, 1);
    w.step();
    w
}

fn kept_out(w: &mut Walk, n: u64, from: [i64; 2], to: [i64; 2]) -> String {
    let no = w.try_send(n, from, to).expect_err("no way");
    assert_eq!(no.name, DOOR_LOCKED, "{}", no.detail);
    no.detail
}

/// Its owner goes in and out, and it is locked before, between and after; a visitor is told which it is and what to do,
/// also while it stands open for its owner, and gets in once it is unlocked.
#[test]
fn it_lets_in_whoever_may_undo_it() {
    let mut w = owned();
    let said = kept_out(&mut w, 2, OUTSIDE, MIDDLE);
    assert!(said.contains(&show(w.gate)), "{said}");
    assert!(said.contains("Knock, or ask its owner."), "{said}");
    assert!(!said.contains(&show(Walk::who(1))), "whose it is: {said}");
    for (from, to) in [(BEFORE, MIDDLE), (MIDDLE, BEFORE)] {
        w.turns.clear();
        w.send(1, from, to);
        while !w.says(OPENS) {
            w.step();
        }
        assert!(w.says(LOCKED));
        kept_out(&mut w, 2, OUTSIDE, MIDDLE);
        w.go(4_000_000, |_| ());
        let turns: Vec<bool> = w.turns.iter().map(|t| t.1).collect();
        assert_eq!(turns, [true, false], "seen open and shut again");
        assert!(w.says(LOCKED) && (w.at(1)[1] - to[1]).abs() < 500);
    }
    w.set(LOCKED, 0);
    w.step();
    w.send(2, OUTSIDE, MIDDLE);
    w.go(0, |_| ());
    assert!(w.at(2)[1] < 61_000, "it is in: {:?}", w.at(2));
}

/// Whoever is inside goes out, may they undo the lock or not, and not in again.
#[test]
fn it_keeps_nobody_in() {
    let mut w = owned();
    w.send(2, MIDDLE, BEFORE);
    w.go(4_000_000, |_| ());
    assert!(w.at(2)[1] > 69_000, "it came out: {:?}", w.at(2));
    assert!(w.turns.len() == 2 && w.says(LOCKED), "{:?}", w.turns);
    kept_out(&mut w, 2, BEFORE, MIDDLE);
}

/// A lock that anybody may undo keeps nobody out; one with a keeper all but the keeper; one that nobody may undo, all;
/// and one undone with something else in the hand, all until it is undone.
#[test]
fn who_may_undo_it_is_what_its_entry_says() {
    let keeper = r#",{"need":"linked","link":"keeper","end":"actor"}"#;
    let no_keeper = r#",{"need":"unlinked","link":"keeper"}"#;
    let key = r#",{"need":"hand","holds":"way:key"}"#;
    let free = r#",{"need":"hand","free":true}"#;
    let anyone = r#""anyone""#;
    // Whether Soul 2, who keeps it, and Soul 3 come in.
    for (who, needs, two, three) in [
        (anyone, "", true, true),
        (anyone, keeper, true, false),
        (anyone, no_keeper, false, false),
        (OWNER, "", false, false),
        (anyone, key, false, false),
        (anyone, free, true, true),
    ] {
        let all = who == anyone && (needs.is_empty() || needs == free);
        let mut w = Walk::with(gate(who, needs));
        let keeps = tie(&mut w, 1, "way:keeper", 2);
        w.set(LOCKED, 1);
        w.step();
        for (n, comes) in [(2, two), (3, three)] {
            let way = w.try_send(n, [OUTSIDE[0], OUTSIDE[1] + 1_500 * n as i64], MIDDLE);
            assert_eq!(way.is_ok(), comes, "{n}: {who} {needs}");
        }
        // The keeper gives it up.
        w.change(vec![Change::Unlink { link: keeps }]);
        w.step();
        let way = w.try_send(4, OUTSIDE, MIDDLE);
        assert_eq!(way.is_ok(), all || needs == no_keeper);
        // And another takes it.
        tie(&mut w, 2, "way:keeper", 5);
        w.step();
        let way = w.try_send(6, [OUTSIDE[0], OUTSIDE[1] - 1_500], MIDDLE);
        assert_eq!(way.is_ok(), all, "{needs}");
    }
}

/// A second ring round the first: two locked gates one behind the other. From the middle and from between them everybody
/// gets out through what is left, and nobody a step farther in.
#[test]
fn two_locked_gates_in_a_row_keep_nobody_in() {
    let mut w = W::new();
    let kind = w.define_as(gate(OWNER, ""));
    let outer = w.lay(&w.hedged, &ROUND);
    let inner = w.lay(&w.hedged, &RING);
    let mut gates = Vec::new();
    for (ring, z) in [(outer, ROUND[2][1]), (inner, IN_SIDE[1])] {
        let locked = BTreeMap::from([(LOCKED, Value::Uint(1))]);
        let mut stands = w.place((2, w.ground), &kind, locked);
        if let Op::Place { at, .. } = &mut stands {
            at.position = Vec3::new(IN_SIDE[0] * 1000, 0, z * 1000);
        }
        gates.push(w.edit(vec![ring, stands]).unwrap()[&2]);
    }
    let mut w = Walk::of(w, gates[1]);
    w.step();
    let named = |w: &Walk, k: usize, said: &str| {
        assert!(said.contains(&show(gates[k])), "{k}: {said}");
        assert_ne!(w.gate, gates[0]);
    };
    let said = kept_out(&mut w, 2, OUT, BEFORE);
    named(&w, 0, &said);
    let said = kept_out(&mut w, 2, OUT, MIDDLE);
    named(&w, 0, &said);
    let said = kept_out(&mut w, 2, BEFORE, MIDDLE);
    named(&w, 1, &said);
    w.send(2, BEFORE, OUT);
    w.go(0, |_| ());
    assert!(w.at(2)[1] > 77_000, "out from between: {:?}", w.at(2));
    w.send(3, MIDDLE, [OUT[0] + 2_000, OUT[1]]);
    w.go(0, |_| ());
    assert!(w.at(3)[1] > 77_000, "out from the middle: {:?}", w.at(3));
}

/// A fence round most of the world: the yard has more ground than the strip that is left round it, and is still inside.
#[test]
fn a_fence_round_most_of_the_world_keeps_out_too() {
    const FAR: i64 = 110_000;
    let round = [
        [-FAR, -FAR],
        [FAR, -FAR],
        [FAR, FAR],
        [-FAR, FAR],
        [-FAR, -FAR],
    ];
    let (strip, yard) = ([-60_000, 118_000], [-60_000, 100_000]);
    let mut w = W::new();
    let kind = w.define_as(gate(OWNER, ""));
    let ring = w.lay(&w.hedged, &round);
    let mut stands = w.place(
        (2, w.ground),
        &kind,
        BTreeMap::from([(LOCKED, Value::Uint(1))]),
    );
    if let Op::Place { at, .. } = &mut stands {
        at.position = Vec3::new(IN_SIDE[0] * 1000, 0, FAR * 1000);
    }
    let gate = w.edit(vec![ring, stands]).unwrap()[&2];
    let mut w = Walk::of(w, gate);
    w.step();
    kept_out(&mut w, 2, strip, yard);
    w.send(3, yard, strip);
    w.go(0, |_| ());
    assert!(w.at(3)[1] > 117_000, "it is out: {:?}", w.at(3));
}

/// A ring with a second gate that is not locked: the visitor goes in by that one.
#[test]
fn a_way_round_is_taken() {
    let mut w = W::new();
    let kind = w.define_as(gate(OWNER, ""));
    let ring = w.lay(&w.hedged, &RING);
    let mut ops = vec![ring];
    for (n, z, locked) in [(2, IN_SIDE[1], 1), (3, RING[0][1], 0)] {
        let fields = BTreeMap::from([(LOCKED, Value::Uint(locked))]);
        let mut stands = w.place((n, w.ground), &kind, fields);
        if let Op::Place { at, .. } = &mut stands {
            at.position = Vec3::new(IN_SIDE[0] * 1000, 0, z * 1000);
        }
        ops.push(stands);
    }
    let gate = w.edit(ops).unwrap()[&2];
    let mut w = Walk::of(w, gate);
    w.step();
    w.send(2, BEFORE, MIDDLE);
    let mut low = i64::MAX;
    w.go(0, |w| low = low.min(w.at(2)[1]));
    assert!(low < 56_000, "it went round: {low}");
    assert!((w.at(2)[1] - MIDDLE[1]).abs() < 500 && w.turns.is_empty());
}

/// Locked while somebody is on the way: they are planned again from the gate, and one who can't go on is told. Locked
/// while somebody is in the doorway: they go on, and the leaf shuts behind them (`Walk::step` sees that it never turns
/// through anybody).
#[test]
fn it_is_locked_while_somebody_is_on_the_way() {
    let mut w = owned();
    w.set(LOCKED, 0);
    w.step();
    w.send(2, BEFORE, MIDDLE);
    while !w.says(OPENS) {
        w.step();
    }
    w.set(LOCKED, 1);
    let mut again = false;
    let took = w.go(4_000_000, |w| {
        again |= w.t.turned_back.contains(&Walk::who(2))
    });
    assert!(again, "it is planned again");
    assert!(w.at(2)[1] > 64_000, "it stays outside: {:?}", w.at(2));
    let said = w.t.turned_away(Walk::who(2)).expect("it is told");
    assert!(
        said.contains("Knock") && took < 12_000_000,
        "{took}: {said}"
    );
    // It stands where the leaf would sweep: that waits until it has gone.
    assert!(w.says(OPENS) && w.says(LOCKED));
    w.send(2, BEFORE, OUTSIDE);
    w.go(4_000_000, |_| ());
    assert!(!w.says(OPENS) && w.says(LOCKED), "shut again");

    let mut w = owned();
    w.set(LOCKED, 0);
    w.step();
    w.send(2, BEFORE, MIDDLE);
    while w.r.controller.carrying(Walk::who(2)).is_none() {
        w.step();
        assert!(w.r.now < 60_000_000);
    }
    w.set(LOCKED, 1);
    w.go(4_000_000, |_| ());
    assert!(w.at(2)[1] < 61_000, "it went on: {:?}", w.at(2));
    assert!(!w.says(OPENS) && w.says(LOCKED));
}

/// #11537: god mode's `own` says whose the lock is, on the gate or on what it is in, over any owner's link; the nearest
/// counts, given to another the key is theirs at once, and what is private and nobody's is nobody's.
#[test]
fn whoever_it_is_given_to_has_the_key() {
    use replica::who_may::{F_ACCESS, F_OWNER, owner_by_mark};
    // Soul 1 has the owner's link.
    let mut w = owned();
    let (gate, ground) = (w.gate, w.w.ground);
    let text = |t: &str| Value::Text(Name::new(t).unwrap());
    let soul = |n| Walk::who(n).to_value();
    // What is set on which, and which of the Souls 1 to 3 come in then.
    let given: [(Id, u64, Value, &[u64]); 11] = [
        (ground, F_OWNER, soul(2), &[2]),
        (gate, F_OWNER, soul(3), &[3]),
        (ground, F_OWNER, soul(1), &[3]),
        (gate, F_OWNER, text("owner:god"), &[]),
        (gate, F_OWNER, text("group:guild"), &[]),
        (gate, F_OWNER, Value::Uint(0), &[1]),
        (ground, F_OWNER, soul(2), &[2]),
        (gate, F_ACCESS, Value::Uint(1), &[2]),
        (gate, F_ACCESS, Value::Uint(2), &[]),
        (gate, F_ACCESS, Value::Uint(0), &[2]),
        (ground, F_OWNER, Value::Uint(0), &[1]),
    ];
    for (node, field, to, comes) in given {
        let said = format!("{to:?} on {}", show(node));
        w.change(vec![Change::Set {
            node,
            field,
            to,
            by: None,
        }]);
        w.step();
        for n in 1..4 {
            let way = w.plan_of(n, OUTSIDE, MIDDLE);
            assert_eq!(way.is_ok(), comes.contains(&n), "{n}: {said}");
        }
        let keys: BTreeSet<Id> = comes.iter().map(|n| Walk::who(*n)).collect();
        assert_eq!(w.t.locks.0[&gate].keys, keys, "{said}");
    }
    let (tree, none) = (w.w.live.tree(), replica::rules::json::Value::Null);
    assert_eq!(owner_by_mark(tree, gate, &none, "souls:owns"), None);
    assert_eq!(owner_by_mark(tree, gate, &none, "way:keeper"), None);
}

/// A gate that is claimed by an act of its own is theirs who claimed it, in anybody's house, and nobody's until then; one
/// that is itself given to somebody is that one's.
#[test]
fn a_gate_that_is_claimed_is_the_claimers() {
    use replica::who_may::F_OWNER;
    let claim = r#""claim":{"who":"anyone","starts":"act","needs":[{"need":"unlinked","link":"owner"}],"effects":[{"change":"link","link":"owner","from":"actor","event":"claimed"}]}"#;
    let undo = r#""unlock":{"who":{"link":"owner"},"starts":"act","needs":[{"need":"state","field":"bolted","is":true}],"effects":[{"change":"set","field":"bolted","to":false,"event":"unlocked"}]}"#;
    let mut w = Walk::with(gate_with(LINKS, &format!(",{undo},{claim}")));
    let (gate, ground) = (w.gate, w.w.ground);
    let give = |w: &mut Walk, node, n| {
        w.change(vec![Change::Set {
            node,
            field: F_OWNER,
            to: Walk::who(n).to_value(),
            by: None,
        }]);
        w.step();
    };
    let keys = |w: &Walk| w.t.locks.0[&gate].keys.clone();
    give(&mut w, ground, 2);
    w.set(LOCKED, 1);
    w.step();
    assert!(keys(&w).is_empty(), "unclaimed");
    tie(&mut w, 1, "souls:owns", 1);
    w.step();
    assert_eq!(keys(&w), BTreeSet::from([Walk::who(1)]));
    give(&mut w, gate, 3);
    assert_eq!(keys(&w), BTreeSet::from([Walk::who(3)]));
}

/// A form that `who` may do, with these `needs`, that opens the gate or shuts it.
fn turns(name: &str, who: &str, needs: &str) -> String {
    let to = name == "open";
    let starts = match who {
        r#""world""# => "timer",
        _ => "act",
    };
    let from = !to;
    format!(
        r#""{name}":{{"who":{who},"starts":"{starts}","needs":[{{"need":"state","field":"open","is":{from}}}{needs}],"effects":[{{"change":"set","field":"open","to":{to},"event":"turned"}}]}}"#
    )
}

/// #11541: a shut gate lets through whoever a form of its own that opens it would let open it: here Soul 1 is its owner,
/// and Soul 2 anybody. The words of the need that is not met are told.
#[test]
fn a_shut_gate_is_open_to_whoever_may_open_it() {
    const BELLS: &str = "Ring the three bells";
    const ELSE: &str = "ask for it to be opened";
    let (anyone, world) = (r#""anyone""#, r#""world""#);
    let is = r#",{"need":"state","field":"rung","is":3,"says":"by_bells"}"#;
    let least = r#",{"need":"state","field":"rung","at_least":3,"says":"by_bells"}"#;
    let most = r#",{"need":"state","field":"rung","at_most":3,"says":"by_bells"}"#;
    let not = r#",{"need":"state","field":"rung","not":3,"says":"by_bells"}"#;
    let key = r#",{"need":"hand","holds":"way:key","says":"by_bells"}"#;
    let no_key = r#",{"need":"hand","holds_none":"way:key","says":"by_bells"}"#;
    let free = r#",{"need":"hand","free":true},{"need":"not_in_hand"}"#;
    let reach = r#",{"need":"within_reach","point":"leaf"}"#;
    let shuts = turns("close", anyone, "");
    let opens = |who: &str, needs: &str| format!("{},{shuts}", turns("open", who, needs));
    let both = format!(
        "{},{}",
        turns("open", world, ""),
        opens(anyone, "").replacen("open", "push", 1)
    );
    let set = |to: u64| format!(r#"{{"change":"set","field":"rung","to":{to}}}"#);
    let ring = |from: u64| {
        let to = set(from + 1);
        format!(
            r#""ring_{from}":{{"who":"anyone","starts":"act","needs":[{{"need":"state","field":"rung","is":{from}}}],"effects":[{to}]}}"#
        )
    };
    // Three bells in one record: two that count, and a last one that opens it and counts from the start again.
    let last = format!(
        r#""ring_2":{{"who":"anyone","starts":"act","needs":[{{"need":"state","field":"open","is":false}},{{"need":"state","field":"rung","is":2,"says":"by_bells"}}],"effects":[{{"change":"set","field":"open","to":true,"event":"turned"}},{}]}}"#,
        set(0)
    );
    let bells = format!("{},{},{last},{shuts}", ring(0), ring(1));
    // A portcullis: an act that opens it in the second of its stages.
    let stage = |sets: &str| {
        format!(r#"{{"steps":[{{"step":"wait","us":1000000}}],"effects":[{sets}]}}"#)
    };
    let wound = format!(
        r#""wind":{{"who":"anyone","starts":"act","stage":"rung","stages":[{},{}]}},{shuts}"#,
        stage(""),
        stage(r#"{"change":"set","field":"open","to":true,"event":"turned"}"#)
    );
    // The gate's forms, how often it is rung, whether Soul 1 and Soul 2 come in, and what the other is told.
    for (forms, rung, [one, two], told) in [
        (opens(anyone, ""), 0, [true, true], ""),
        (opens(anyone, reach), 0, [true, true], ""),
        (opens(world, ""), 0, [false, false], ELSE),
        (opens(world, is), 2, [false, false], BELLS),
        (opens(world, is), 3, [false, false], ELSE),
        (opens(OWNER, ""), 0, [true, false], ELSE),
        (opens(anyone, is), 2, [false, false], BELLS),
        (opens(anyone, is), 3, [true, true], ""),
        (opens(anyone, least), 2, [false, false], BELLS),
        (opens(anyone, least), 4, [true, true], ""),
        (opens(anyone, most), 3, [true, true], ""),
        (opens(anyone, most), 4, [false, false], BELLS),
        (opens(anyone, not), 3, [false, false], BELLS),
        (opens(anyone, not), 4, [true, true], ""),
        (opens(OWNER, least), 4, [true, false], ELSE),
        (opens(anyone, key), 0, [false, false], BELLS),
        (opens(anyone, no_key), 0, [false, false], BELLS),
        (opens(anyone, free), 0, [true, true], ""),
        (wound, 0, [false, false], "do its act wind first"),
        (both, 0, [true, true], ""),
        (bells.clone(), 0, [false, false], BELLS),
        (bells.clone(), 1, [false, false], BELLS),
        (bells, 2, [false, false], "do its act ring_2 first"),
        // No form opens it: its record says nothing of who may.
        (shuts.clone(), 0, [true, true], ""),
    ] {
        let mut w = Walk::with(gate_of(&forms));
        tie(&mut w, 1, "souls:owns", 1);
        w.set(RUNG, rung);
        w.step();
        for (n, comes) in [(1, one), (2, two)] {
            let way = w.plan_of(n, OUTSIDE, MIDDLE);
            assert_eq!(way.is_ok(), comes, "{n}, rung {rung}: {forms}");
            if let Err(no) = way {
                assert!(no.name == DOOR_LOCKED && no.detail.contains(told), "{no:?}");
            }
            assert!(w.plan_of(n, MIDDLE, OUTSIDE).is_ok(), "{n} gets out");
        }
        // It stands open: everybody comes in, whoever may open it.
        w.set(OPENS, 1);
        w.step();
        assert!(w.plan_of(2, OUTSIDE, MIDDLE).is_ok(), "open: {forms}");
    }
}

/// A gate that its owner alone opens, whoever shuts it: it opens for them and shuts behind them, and so it does behind one
/// who goes out; while somebody holds it open it stays so.
#[test]
fn it_shuts_behind_whoever_it_let_through() {
    let held = r#",{"need":"unlinked","link":"holder"}"#;
    let opens = turns("open", OWNER, "");
    for shuts in [
        format!(",{}", turns("close", OWNER, "")),
        format!(",{}", turns("close", r#""world""#, "")),
        String::new(),
        format!(",{}", turns("close", OWNER, held)),
    ] {
        let mut w = Walk::with(gate_of(&format!("{opens}{shuts}")));
        tie(&mut w, 1, "souls:owns", 1);
        w.step();
        w.send(1, BEFORE, MIDDLE);
        w.send(2, [-58_500, 58_500], [-58_000, 72_000]);
        w.go(4_000_000, |_| ());
        assert!(w.at(1)[1] < 61_000 && w.at(2)[1] > 69_000, "{shuts}");
        assert!(
            !w.says(OPENS) && !w.turns.is_empty(),
            "{shuts}: {:?}",
            w.turns
        );
        kept_out(&mut w, 2, OUTSIDE, MIDDLE);
        if !shuts.contains("holder") {
            continue;
        }
        let link = tie(&mut w, 2, "way:holder", 3);
        w.send(1, MIDDLE, BEFORE);
        w.go(4_000_000, |_| ());
        assert!(w.says(OPENS), "somebody holds it open");
        w.change(vec![Change::Unlink { link }]);
        w.go(4_000_000, |_| ());
        assert!(!w.says(OPENS), "and lets it go");
    }
}

/// No tick reads an entry again while nothing of the gate changes.
#[test]
fn a_still_world_keeps_its_locks() {
    let mut w = owned();
    let locks = Arc::clone(&w.t.locks);
    assert_eq!(locks.0.len(), 1);
    for _ in 0..20 {
        w.step();
    }
    assert!(Arc::ptr_eq(&locks, &w.t.locks), "{TICK} µs each");
}
