//! #11543: a world's own rule for how fast a Soul goes on a walk, in lockstep. In the rain everybody walks twice as fast,
//! whoever sends the walk; what a rule says as an act starts holds for all of it; a crew with its load is not asked for;
//! and a rule that goes wrong is a walk at the world's own pace.
use super::*;
use replica::addons::{Named, Question};
use replica::sky::{self, Calendar, DAY_US};
use sim::daylight;
use worldd::addons::{FOLDER, Start, Wishes};

#[path = "../../../../tests/heard_sky/rule_module.rs"]
mod rule_module;
use rule_module::{ANSWERS, LOOPS, module};

/// The words a rule is told that these ask for, where they lie in its input: the weather, and x in mm.
const WEATHER: u8 = 8 * 8;
const X: u8 = 9 * 8;
const EQUALS: u8 = 0x51;
const MORE_THAN: u8 = 0x55;

/// A signed number as WebAssembly writes one.
fn leb(mut n: i64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let low = (n & 0x7f) as u8;
        n >>= 7;
        if (n == 0 && low & 0x40 == 0) || (n == -1 && low & 0x40 != 0) {
            out.push(low);
            return out;
        }
        out.push(low | 0x80);
    }
}

/// A pace's module that answers `per_cent` whatever it is asked.
fn always(per_cent: i64) -> Vec<u8> {
    module([0; 12], &[vec![0x42], leb(per_cent)].concat())
}

/// A pace's module: `if word is than { per_cent } else { 0 }`.
fn when(word: u8, is: u8, than: i64, per_cent: i64) -> Vec<u8> {
    let body = [
        vec![0x41, 0, 0x29, 3, word, 0x42],
        leb(than),
        vec![is, 0x04, 0x7e, 0x42],
        leb(per_cent),
        vec![0x05, 0x42, 0, 0x0b],
    ];
    module([0; 12], &body.concat())
}

/// The world's own rules: the weather `kind` all day, and `pace`, each kept as `worldd addon` keeps it in a folder of the
/// test `of`.
fn rules(of: &str, kind: i64, pace: Option<&[u8]>) -> Start {
    let dir = std::env::temp_dir().join(format!("pace-rule-{of}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    let kept = |called: &str, bytes: &[u8]| {
        let module = [vec![0x12, 32], sha256(bytes).to_vec()].concat();
        let file = format!("{}.wasm", to_hex(&module));
        std::fs::write(dir.join(FOLDER).join(file), bytes).unwrap();
        let name = Name::new(called).unwrap();
        Some(Named { name, module })
    };
    let mut asked = Wishes::from([(
        Question::Weather,
        kept("one_kind", &module([kind; 12], ANSWERS)),
    )]);
    if let Some(pace) = pace {
        asked.insert(Question::Pace, kept("some_pace", pace));
    }
    Start { dir, asked }
}

/// The yard on 4 Mar 2027 from midnight on, `souls` joined, its server started for the rules `own`.
fn ruled(world: (&str, &[(String, Json)]), souls: u64, own: Start) -> Paced {
    let cal = Calendar {
        day_s: 86_400,
        origin: sky::days_from_civil(2027, 3, 4) * DAY_US,
        offsets: vec![(0, 0)],
    };
    Paced::start_with(world, souls, |cfg| {
        cfg.sky = Some(daylight::Config::today(cal, 3369));
        cfg.addons = Some(own);
    })
}

const CLEAR: i64 = 0;
const RAIN: i64 = 2;

#[test]
fn a_rule_makes_every_walk_faster_in_the_rain_and_none_in_clear_weather() {
    let (facts, entries, _) = walled_yard();
    let world = (facts.as_str(), entries.as_slice());
    let hurry = when(WEATHER, EQUALS, RAIN, 200);
    let mut plain = ruled(world, 3, rules("plain", RAIN, None));
    let took = ERRANDS.map(|e| e(&mut plain));
    plain.w.world.stop();

    let mut wet = ruled(world, 3, rules("wet", RAIN, Some(&hurry)));
    let quick = ERRANDS.map(|e| e(&mut wet));
    println!("errands in rain: {took:?} ticks, and with the rule {quick:?}");
    for (slow, fast) in took.into_iter().zip(quick) {
        // Sitting down takes as long in both.
        let half = slow / 2;
        assert!((half - 25..=half + 40).contains(&fast), "{fast} of {slow}");
    }
    let r = wet.w.replay();
    let held = replica::addons::read(r.tree().node(r.tree().root()).unwrap().fields()).unwrap();
    let named = |q| held.named(q).map(|n| n.name.as_str().to_owned());
    assert_eq!(named(Question::Pace).as_deref(), Some("some_pace"));
    assert_eq!(named(Question::Weather).as_deref(), Some("one_kind"));
    let wet = wet.w.bytes();

    let mut again = ruled(world, 3, rules("again", RAIN, Some(&hurry)));
    for e in ERRANDS {
        e(&mut again);
    }
    assert!(again.w.bytes() == wet, "the same again, byte for byte");

    // It is there and answers 0: each errand takes as long as without it.
    let mut dry = ruled(world, 3, rules("dry", CLEAR, Some(&hurry)));
    assert_eq!(ERRANDS.map(|e| e(&mut dry)), took);
    dry.w.world.stop();
}

/// On a server that runs rules, a world that asks for none is the one it is on any other, byte for byte.
#[test]
fn a_world_that_asks_for_no_rule_writes_what_it_writes_anywhere() {
    let (facts, entries, _) = walled_yard();
    let world = (facts.as_str(), entries.as_slice());
    let walked = |own: Option<Start>| {
        let mut p = Paced::start_with(world, 2, |cfg| cfg.addons = own);
        p.walked(0, 36_000_000 - FAR, -20_000_000);
        p.sat_down(1, "chair");
        p.w.bytes()
    };
    let none = Start {
        asked: Wishes::new(),
        ..rules("none", CLEAR, None)
    };
    assert!(walked(Some(none)) == walked(None));
}

/// Asked once, as the act starts: a walk that begins where the rule hurries keeps that pace to its end, 8 m into the part
/// where it doesn't; and the walk back, which begins there, goes at the world's own all the way.
#[test]
fn what_a_rule_says_as_a_walk_starts_holds_to_its_end() {
    let (facts, entries, _) = walled_yard();
    let own = rules(
        "from-the-east",
        CLEAR,
        Some(&when(X, MORE_THAN, 16_000, 200)),
    );
    let mut p = ruled((&facts, &entries), 1, own);
    let (near, far) = (36_000_000 - FAR, 36_000_000);
    p.walked(0, far, -20_000_000);
    let there = p.walked(0, near, -20_000_000);
    let back = p.walked(0, far, -20_000_000);
    println!("{there} ticks there, {back} back");
    assert!((190..=230).contains(&there), "28 m at 2.8 m/s: {there}");
    assert!((390..=440).contains(&back), "28 m at 1.4 m/s: {back}");
    p.w.world.stop();
}

#[test]
fn a_crew_with_its_load_is_not_asked_for() {
    let (facts, entries, slots) = walled_yard();
    let own = rules("crew", CLEAR, Some(&always(200)));
    past_a_wall(ruled((&facts, &entries), 2, own), &slots);
}

/// One that never ends, one that crashes, three whose answers no pace is, one that is no module, and one whose file is
/// gone.
#[test]
fn a_rule_that_fails_is_a_walk_at_the_worlds_own_pace() {
    let (facts, entries, _) = walled_yard();
    let world = (facts.as_str(), entries.as_slice());
    let walk = |own: Start| {
        let mut p = ruled(world, 1, own);
        let took = p.walked(0, 36_000_000 - FAR, -20_000_000);
        p.w.world.stop();
        took
    };
    let own = walk(rules("own", CLEAR, None));
    let gone = rules("gone", CLEAR, Some(&always(200)));
    std::fs::remove_dir_all(gone.dir.join(FOLDER)).unwrap();
    assert_eq!(walk(gone), own, "gone");
    for (of, bytes) in [
        ("loops", module([0; 12], LOOPS)),
        ("crashes", module([0; 12], &[0x00])),
        ("too-fast", always(201)),
        ("too-slow", always(49)),
        ("backwards", always(-100)),
        ("text", b"no module".to_vec()),
    ] {
        assert_eq!(walk(rules(of, CLEAR, Some(&bytes))), own, "{of}");
    }
}
