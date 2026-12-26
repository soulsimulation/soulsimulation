//! #10418: a creator's edits in a world where many are at work. An edit is looked at off the clock and written only on the
//! ground it was looked at with, and so is all else that makes the walkers a new map: each has its turn, and nobody loses
//! what they do because somebody else was first.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Who is at work: some carry a stool about (walkers go round it, so each pick-up and set-down makes the ground anew),
/// some open and shut a gate, some walk by.
const CARRY: usize = 30;
const GATES: usize = 10;
const WALK: usize = 10;

/// Where the stool of `k`, or the gate, stands, m: two rows on either side of where the chairs are put.
fn post(k: usize) -> [i64; 2] {
    let side = if k.is_multiple_of(2) { 1 } else { -1 };
    let row = (k / 2) as i64;
    [-15 + 3 * (row % 10), side * (8 + 5 * (row / 10))]
}

/// Flat ground of 128 m a side with a chair, the stools and the gates on it.
fn yard() -> String {
    yard_with(&[])
}

/// The same with hedges, each by where its middle is and half its length and width, mm.
fn yard_with(hedges: &[([i64; 2], [i64; 2])]) -> String {
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tiles: Vec<String> = (-4..4)
        .flat_map(|z| (-4..4).map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let kinds: Vec<String> = ["chair", "stool", "field_gate", "hedge"]
        .iter()
        .zip(["c1", "c2", "c3", "c4"])
        .map(|(k, hash)| {
            let hash = hash.repeat(32);
            format!(r#"{{"ref":"core-{k}@1","hash":"{hash}","name":"eden:{k}","form":"point"}}"#)
        })
        .collect();
    let thing_at = |id: String, k: &str, [x, z]: [i64; 2], solid: [i64; 3]| {
        let [w, d, h] = solid;
        format!(
            r#"{{"id":"{id}","def":"core-{k}@1","ref":"core-{k}@1","parent":null,
            "pose":[{x},0,{z},0],"world":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}",
            "entry":"eden:{k}","solids":[[0,0,{w},{d},0,0,{h}]]}}"#
        )
    };
    let thing =
        |id: String, k: &str, at: [i64; 2], solid| thing_at(id, k, at.map(|m| 1_000 * m), solid);
    let mut things = vec![thing("chair".into(), "chair", [40, 40], [220, 209, 500])];
    for k in 0..CARRY {
        things.push(thing(
            format!("stool{k}"),
            "stool",
            post(k),
            [180, 180, 675],
        ));
    }
    for k in 0..GATES {
        let at = post(CARRY + k);
        things.push(thing(
            format!("gate{k}"),
            "field_gate",
            at,
            [790, 40, 1_320],
        ));
    }
    for (k, (at, [w, d])) in hedges.iter().enumerate() {
        things.push(thing_at(format!("hedge{k}"), "hedge", *at, [*w, *d, 2_000]));
    }
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{}],"things":[{}],"doors":[],"places":[],"bake":{{}},"byRef":{{}},
        "ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        kinds.join(","),
        things.join(","),
        tiles.join(",")
    )
}

/// How long the world's ticks took since it started, as it says itself.
fn ticks(w: &Seeded) -> String {
    let said = std::fs::read_to_string(w.dir.join("health.json")).unwrap_or_default();
    let from = said.find("\"ticks\"").unwrap_or(0);
    let to = said.find(",\"inverted_stamps\"").unwrap_or(from);
    said[from..to.max(from)].to_owned()
}

/// How often an edit is sent again before the creator gives it up.
const TRIES: usize = 5;

/// One thing somebody at work asked: when, what, what was answered, and after how long.
struct Deed {
    at: Instant,
    what: &'static str,
    said: String,
    /// The words of a refusal.
    words: String,
    took: Duration,
    /// What it was refused with before, where it was asked for again.
    no: Vec<String>,
}

impl Deed {
    /// `what`, asked at `at` and answered `got` after `took`: `done`, or the name of what is in the way.
    fn new(what: &'static str, at: Instant, took: Duration, got: &Got) -> Deed {
        Deed {
            at,
            what,
            said: match got.kind {
                1 => "done".into(),
                _ => got.reason.clone(),
            },
            words: got.detail.clone(),
            took,
            no: Vec::new(),
        }
    }

    /// `ask`ed until it is done, a minute at most; not again where asking helps nothing: there is nothing in the hand to
    /// set down, or somebody stands where it would lie. It took from the first asking to the last answer.
    fn until_done(what: &'static str, mut ask: impl FnMut() -> Got) -> Deed {
        let (at, mut no) = (Instant::now(), Vec::new());
        loop {
            let got = ask();
            let ends = got.kind == 1 || ["not-held", "edit.would-bury"].contains(&&*got.reason);
            if ends || at.elapsed() > Duration::from_secs(60) {
                let deed = Deed::new(what, at, at.elapsed(), &got);
                return Deed { no, ..deed };
            }
            no.push(got.reason);
        }
    }
}

/// Of the `deeds` from `from` on and before `to`: by what it was, how often each answer came, and how long those that
/// were done took, with what they were refused with on the way; and the words of the first of each refusal.
fn told(deeds: &[Deed], (from, to): (Instant, Instant)) -> String {
    type Count<'a> = BTreeMap<&'a str, usize>;
    let mut by: BTreeMap<&str, (Count, Count, Vec<Duration>)> = BTreeMap::new();
    let mut words: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for a in deeds.iter().filter(|a| (from..to).contains(&a.at)) {
        let (said, no, took) = by.entry(a.what).or_default();
        *said.entry(&a.said).or_default() += 1;
        a.no.iter().for_each(|n| *no.entry(n).or_default() += 1);
        if a.said == "done" {
            took.push(a.took);
        } else {
            words.entry((a.what, &a.said)).or_insert(&a.words);
        }
    }
    let mut all = String::new();
    for (what, (said, no, mut took)) in by {
        took.sort();
        let after = match took.last() {
            Some(most) => format!("{:?} (median), {most:?} (longest)", took[took.len() / 2]),
            None => "never".into(),
        };
        all += &format!(
            "\n#10384     {what}: {said:?}; done after {after}; refused on the way {no:?}"
        );
    }
    for ((what, said), words) in words {
        all += &format!("\n#10384       {what}, {said}: {words}");
    }
    all
}

/// What the creator is told, how long the first try of each took, and how long all of its tries.
#[derive(Default)]
struct Told {
    first: BTreeMap<String, usize>,
    again: BTreeMap<String, usize>,
    tries: Vec<usize>,
    given_up: usize,
    took: Vec<Duration>,
    whole: Vec<Duration>,
}

impl Told {
    /// `ask`ed with the version to plan on until it is done, [`TRIES`] times at most: whether it is.
    fn until_done(&mut self, version: &mut u64, mut ask: impl FnMut(u64) -> Got) -> bool {
        let began = Instant::now();
        for n in 1..=TRIES {
            let sent = Instant::now();
            let got = ask(*version);
            *version = (*version).max(got.version);
            let why = got.detail.split(';').next().unwrap_or_default();
            let name = match got.kind {
                1 => "done".to_owned(),
                _ => format!("{} ({why})", got.reason),
            };
            let said = match n {
                1 => {
                    self.took.push(sent.elapsed());
                    &mut self.first
                }
                _ => &mut self.again,
            };
            *said.entry(name).or_default() += 1;
            if got.kind == 1 {
                self.tries.push(n);
                self.whole.push(began.elapsed());
                return true;
            }
        }
        self.given_up += 1;
        false
    }
}

impl std::fmt::Display for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [mut took, mut whole] = [self.took.clone(), self.whole.clone()];
        took.sort();
        whole.sort();
        write!(
            f,
            "first try {:?}; again {:?}; tries until done {:?}, given up {}; the first answer after {:?} (median), {:?} \
             (longest); done after {:?} (median), {:?} (longest)",
            self.first,
            self.again,
            self.tries,
            self.given_up,
            took.get(took.len() / 2),
            took.last(),
            whole.get(whole.len() / 2),
            whole.last()
        )
    }
}

/// `many` chairs in one edit, close together in the middle, as the yard's own is.
fn chairs(w: &Seeded, im: &import_eden::Import, many: usize) -> Vec<Op> {
    let source = im.tree.node(im.tree.handle(im.nodes["chair"]).unwrap());
    let (kind, fields) = source
        .map(|n| (n.kind().clone(), n.fields().clone()))
        .unwrap();
    let chair = |n: i64| Op::Place {
        name: n as u64 + 1,
        kind: kind.clone(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: v3((n % 20 - 10) * 600_000, 0, (n / 20 - 5) * 600_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: fields.clone(),
    };
    (0..many as i64).map(chair).collect()
}

/// `soul` walks to `[x, z]`, m.
fn goes(soul: &mut Hand, w: &Seeded, [x, z]: [i64; 2]) -> Got {
    soul.walk_to(w.ground, v3(x * M, 0, z * M));
    socket_end(&mut soul.s)
}

/// `soul`, whose body is `me`, picks up the `stool` that stands at `[x, z]` or a metre on, and sets it down at the other
/// of the two: when it asked for each, and what it was told.
fn carries(
    (soul, me): (&mut Hand, Id),
    w: &Seeded,
    stool: Id,
    [x, z]: [i64; 2],
    on: bool,
) -> [(&'static str, Instant, Duration, Got); 2] {
    let named = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
    let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
    let at = Instant::now();
    let got = soul.act("eden:pick_up", me, named);
    let up = ("a stool picked up", at, at.elapsed(), got);
    goes(soul, w, [x + i64::from(on), z + 2 * z.signum()]);
    let here = Value::Text(Name::new("place:here").unwrap());
    let at = Instant::now();
    let got = soul.act("hands:set-down", stool, BTreeMap::from([(1, here)]));
    [up, ("a stool set down", at, at.elapsed(), got)]
}

/// As [`carries`], each asked for until `soul` has the stool, or it lies where it should; and the round of both, with the
/// walk between them.
fn carries_until_done(
    (soul, me): (&mut Hand, Id),
    w: &Seeded,
    stool: Id,
    [x, z]: [i64; 2],
    on: bool,
) -> Vec<Deed> {
    let named = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
    let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
    let up = Deed::until_done("a stool picked up", || {
        soul.act("eden:pick_up", me, named.clone())
    });
    if up.said != "done" {
        return vec![up];
    }
    let at = Instant::now();
    let got = goes(soul, w, [x + i64::from(on), z + 2 * z.signum()]);
    let walk = Deed::new("a walk between", at, at.elapsed(), &got);
    let here = BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    let down = Deed::until_done("a stool set down", || {
        soul.act("hands:set-down", stool, here.clone())
    });
    let round = Deed {
        what: "a whole round",
        at: up.at,
        said: down.said.clone(),
        words: down.words.clone(),
        took: up.at.elapsed(),
        no: Vec::new(),
    };
    vec![up, walk, down, round]
}

/// The yard served, with `souls` Souls in it and its creator.
fn busy(name: &str, souls: usize) -> (Seeded, import_eden::Import, Actor, PathBuf, Served) {
    busy_with(name, souls, &[])
}

/// The same, with what a debug build is told.
fn busy_with(
    name: &str,
    souls: usize,
    env: &[(&str, &str)],
) -> (Seeded, import_eden::Import, Actor, PathBuf, Served) {
    busy_in(name, souls, env, None)
}

/// The same, a Soul there putting on any of `bodies`, a catalogue.
fn busy_in(
    name: &str,
    souls: usize,
    env: &[(&str, &str)],
    bodies: Option<&str>,
) -> (Seeded, import_eden::Import, Actor, PathBuf, Served) {
    busy_on(&yard(), name, souls, env, bodies)
}

/// The same, the facts `text` served.
fn busy_on(
    text: &str,
    name: &str,
    souls: usize,
    env: &[(&str, &str)],
    bodies: Option<&str>,
) -> (Seeded, import_eden::Import, Actor, PathBuf, Served) {
    let d = scratch(name);
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, text, souls as u64, (-50, -50), Some(&entries));
    let im = import_eden::load(text).unwrap();
    let author = creator(0xda);
    static_creator(&w, author.0);
    if let Some(bodies) = bodies {
        std::fs::write(w.dir.join("bodies.json"), bodies).unwrap();
    }
    let socket = d.join("s");
    let served = serve_env(&w, &socket, None, env);
    if env.iter().any(|(name, _)| *name == "WORLDD_TEST_CLOCK") {
        on_test_clock(&w, &socket);
    }
    served.line("listening ", 120);
    (w, im, author.1, socket, served)
}

/// Waits until `there` counts `all` of those at work, two minutes at most.
fn all_there(there: &AtomicUsize, all: usize) {
    let began = Instant::now();
    while there.load(Relaxed) < all {
        let within = began.elapsed() < Duration::from_secs(120);
        assert!(within, "SETUP: they never stood where they work");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One at work, counted until this goes, however its thread ends.
struct AtWork<'a>(&'a AtomicUsize);

impl Drop for AtWork<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

/// Ten Souls set their stools down at once, again and again, while the creator puts twenty chairs down between them and
/// takes them away: nobody is told that the world went on meanwhile, and every one of it is done at its first asking.
#[test]
fn i10418_everybody_has_their_turn() {
    let (w, im, author, socket, served) = busy("i10418-turn", 10);
    let chairs = chairs(&w, &im, 20);
    let (w, nodes, socket) = (&w, &im.nodes, &socket);
    let _tells = Tells(w, &served, Instant::now());
    let began = Instant::now();
    let (ready, at_work) = (AtomicUsize::new(0), AtomicUsize::new(10));
    let (ready, at_work) = (&ready, &at_work);
    std::thread::scope(|s| {
        let carrying: Vec<_> = (0..10)
            .map(|k| {
                s.spawn(move || {
                    let _at_work = AtWork(at_work);
                    let mut soul = Hand::new(socket, w, w.souls[k]);
                    let [x, z] = post(k);
                    goes(&mut soul, w, [x, z + z.signum()]);
                    let me = body_of(w, soul.soul);
                    ready.fetch_add(1, Relaxed);
                    all_there(ready, 10);
                    let stool = nodes[format!("stool{k}").as_str()];
                    let mut deeds = Vec::new();
                    for n in 0..6 {
                        for deed in carries((&mut soul, me), w, stool, [x, z], n % 2 == 0) {
                            let (what, at, took, got) = &deed;
                            let at = *at - began;
                            println!(
                                "#10418 {k}: {what}, asked at {at:?}, after {took:?}: {got:?}"
                            );
                            deeds.push(deed);
                        }
                    }
                    deeds
                })
            })
            .collect();
        all_there(ready, 10);
        let mut link = connect_socket(socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let (mut version, mut edits) = (0, 0);
        while at_work.load(Relaxed) > 0 {
            for asked in [
                edit_batch_intent(w, author, edits + 1, version, chairs.clone()),
                asked_intent(w, author, edits + 2, version, &Asked::Undo),
            ] {
                let length = u32::try_from(asked.len()).unwrap().to_be_bytes();
                link.write_all(&length).unwrap();
                link.write_all(&asked).unwrap();
                let got = socket_end(&mut link);
                assert_eq!(got.kind, 1, "after {edits} edits: {got:?}");
                version = version.max(got.version);
            }
            edits += 2;
            let at = began.elapsed();
            println!("#10418 {edits} edits and undos at {at:?}: {}", ticks(w));
        }
        let mut longest = std::collections::BTreeMap::new();
        for deeds in carrying {
            for (what, _, took, got) in deeds.join().unwrap() {
                assert_eq!(got.kind, 1, "{what}: {got:?}");
                let most = longest.entry(what).or_insert(took);
                *most = took.max(*most);
            }
        }
        let all = began.elapsed();
        println!("#10418 {edits} edits and undos in {all:?}; the Souls' longest waits {longest:?}");
        assert!(edits > 2, "SETUP: the creator was at work all the while");
    });
}

/// Puts what `soul` holds down where it stands, its answer to be read after.
fn sets_down(soul: &mut Hand, stool: Id) {
    let here = Value::Text(Name::new("place:here").unwrap());
    soul.send_to("hands:set-down", Some(stool), BTreeMap::from([(1, here)]));
}

/// `soul`, whose body is `me`, asks for the `stool` in its hand, its answer to be read after.
fn picks_up(soul: &mut Hand, me: Id, stool: Id) {
    let named = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
    let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
    soul.send_to("eden:pick_up", Some(me), named);
}

/// On the test clock, with each map the walkers get of several acts held against the one a start builds, and the
/// checker's own ground against one built whole.
const HELD_AGAINST: [(&str, &str); 3] = [
    ("WORLDD_TEST_CLOCK", "1"),
    ("WORLDD_TEST_MAP", "1"),
    ("WORLDD_TEST_OWN_TOWN", "1"),
];

/// Ten Souls who set their stools down in one tick: one map is made for all ten, and it is the ground a start builds from
/// the world as it is then, for the walkers and for the checker. The same of picking them up again.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "what the world says of its map is a debug build's only"
)]
fn i10418_ten_who_set_down_in_one_tick_share_one_map() {
    let (w, im, _, socket, served) = busy_with("i10418-share", 10, &HELD_AGAINST);
    let mut souls: Vec<_> = (0..10)
        .map(|k| {
            let mut soul = Hand::new(&socket, &w, w.souls[k]);
            let [x, z] = post(k);
            goes(&mut soul, &w, [x, z + z.signum()]);
            let me = body_of(&w, soul.soul);
            (soul, me, im.nodes[format!("stool{k}").as_str()])
        })
        .collect();
    let mut said: Vec<String> = Vec::new();
    for round in 0..4 {
        for (soul, me, stool) in &mut souls {
            match round % 2 {
                0 => picks_up(soul, *me, *stool),
                _ => sets_down(soul, *stool),
            }
        }
        for (k, (soul, ..)) in souls.iter_mut().enumerate() {
            let got = socket_end(&mut soul.s);
            assert_eq!(got.kind, 1, "round {round}, Soul {k}: {got:?}");
        }
        // The checker's thread takes a part in while it idles.
        std::thread::sleep(Duration::from_secs(4));
        let new: Vec<String> = served.lines.try_iter().collect();
        let tells = |what: &str| new.iter().filter(|l| l.contains(what)).count();
        println!("#10418 round {round}: {new:?}");
        assert_eq!(tells("test-several: 10 written"), 1, "round {round}");
        assert!(tells("test-own-town: ") > 0, "round {round}: compared");
        said.extend(new);
    }
    let says = |what: &str| said.iter().filter(|l| l.contains(what)).cloned().collect();
    let [maps, own]: [Vec<String>; 2] = [says("test-map "), says("test-own-town: ")];
    assert!(maps.len() >= 2, "each set-down's map compared: {maps:?}");
    assert!(maps.iter().all(|l| l.contains(" differ=0 ")), "{maps:?}");
    let same = |l: &String| l.ends_with(" classes that differ=0");
    assert!(own.iter().all(same), "{own:?}");
}

/// Two Souls stand in the two ends of a passage, a third in its middle, and both put a stool down before them in one tick:
/// each alone leaves the third the other way out, both together shut it in. The first asked is written where it asked, and
/// the second, whichever of the two it is, goes down in the next place near that leaves the third a way out.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "what the world says of its map is a debug build's only"
)]
fn i10418_of_two_that_shut_a_soul_in_only_together_the_first_is_written() {
    // One metre wide and eight long.
    let hedges = [([0, 600], [4_000, 100]), ([0, -600], [4_000, 100])];
    // The second looks past several places: as long as it needs, however busy the machine is (#9535).
    let [clock, map, town] = HELD_AGAINST;
    let env = [clock, map, town, ("WORLDD_TEST_LOOKS_FOR_MS", "60000")];
    for first in [0, 1] {
        let name = format!("i10418-shut-{first}");
        let text = yard_with(&hedges);
        let (w, im, _, socket, served) = busy_on(&text, &name, 3, &env, None);
        let mut souls = [0, 1, 2].map(|k| Hand::new(&socket, &w, w.souls[k]));
        let inside = goes(&mut souls[2], &w, [0, 0]);
        assert_eq!(inside.kind, 1, "SETUP: in the passage: {inside:?}");
        let stools = [0, 1].map(|k| im.nodes[format!("stool{k}").as_str()]);
        for (k, end) in [-1, 1].into_iter().enumerate() {
            let soul = &mut souls[k];
            let [x, z] = post(k);
            goes(soul, &w, [x, z + z.signum()]);
            let me = body_of(&w, soul.soul);
            picks_up(soul, me, stools[k]);
            let got = socket_end(&mut soul.s);
            assert_eq!(got.kind, 1, "SETUP: {k} has its stool: {got:?}");
            goes(soul, &w, [6 * end, 0]);
            let got = goes(soul, &w, [2 * end, 0]);
            assert_eq!(got.kind, 1, "SETUP: {k} in its end: {got:?}");
        }
        let order = [first, 1 - first];
        for k in order {
            sets_down(&mut souls[k], stools[k]);
        }
        let got = order.map(|k| socket_end(&mut souls[k].s));
        let said: Vec<String> = served.lines.try_iter().collect();
        println!("#10418 {first} first: {got:?} {said:?}");
        let together = "test-several: 2 do not stand together";
        assert!(said.iter().any(|l| l.contains(together)), "{said:?}");
        assert_eq!(got[0].kind, 1, "the first: {:?}", got[0]);
        assert_eq!(got[1].kind, 1, "the second, elsewhere: {:?}", got[1]);
        // The second goes away, and the third walks out at that end.
        let end = if first == 0 { 6 } else { -6 };
        let away = goes(&mut souls[order[1]], &w, [2 * end, 0]);
        assert_eq!(away.kind, 1, "the second goes away: {away:?}");
        let out = goes(&mut souls[2], &w, [end, 0]);
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let ground = t.handle(w.ground).unwrap();
        let lies = order.map(|k| {
            let stool = t.handle(stools[k]).unwrap();
            let on_ground = sim::ground::scene::xform_to(t, stool, ground).unwrap();
            on_ground.point(v3(0, 0, 0)).unwrap()
        });
        println!("#10418 {first} first: the stools lie at {lies:?}");
        assert_eq!(out.kind, 1, "out of it, the stools at {lies:?}: {out:?}");
    }
}

/// Seven Souls change their bodies while an eighth carries a stool about: each has its answer, and the stool is picked up
/// and set down at the first asking.
#[test]
fn i10418_who_change_their_bodies_hold_up_nobody() {
    let row = |preset: &str, hash: &str, size: &str| {
        let hash = hash.repeat(32);
        format!(
            r#"{{"preset":"{preset}","hash":"{hash}","size":"{size}","height":1750,"hover":0}}"#
        )
    };
    let bodies = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{},{}]}}"#,
        row("one", "61", "standard"),
        row("other", "62", "medium")
    );
    let (w, im, _, socket, served) = busy_in("i10418-bodies", 8, &[], Some(&bodies));
    let _tells = Tells(&w, &served, Instant::now());
    let (w, socket) = (&w, &socket);
    let (stop, ready) = (AtomicBool::new(false), AtomicUsize::new(0));
    let (stop, ready) = (&stop, &ready);
    std::thread::scope(|s| {
        let _stops = Stops(stop);
        let changing: Vec<_> = (1..8)
            .map(|k| {
                s.spawn(move || {
                    let mut soul = Hand::new(socket, w, w.souls[k]);
                    goes(&mut soul, w, [4 * k as i64 - 16, 25]);
                    ready.fetch_add(1, Relaxed);
                    let mut changed = 0;
                    while !stop.load(Relaxed) {
                        let preset = ["one", "other"][changed % 2].as_bytes().to_vec();
                        let words = BTreeMap::from([(worldd::words::WORDS, Value::Bytes(preset))]);
                        let named = BTreeMap::from([(1, Value::Map(words))]);
                        soul.send_to(skills::wear::VERB, None, named);
                        let got = socket_end(&mut soul.s);
                        // Of those who ask on one map the first is written; the others ask again.
                        let again = got.reason == "body-change-stale";
                        assert!(got.kind == 1 || again, "{got:?}");
                        changed += usize::from(got.kind == 1);
                    }
                    changed
                })
            })
            .collect();
        let mut soul = Hand::new(socket, w, w.souls[0]);
        let [x, z] = post(0);
        goes(&mut soul, w, [x, z + z.signum()]);
        let me = body_of(w, soul.soul);
        all_there(ready, 7);
        let (stool, began) = (im.nodes["stool0"], Instant::now());
        for n in 0..3 {
            for (what, _, took, got) in carries((&mut soul, me), w, stool, [x, z], n % 2 == 0) {
                println!("#10418 {what} beside changing bodies, after {took:?}: {got:?}");
                assert_eq!(got.kind, 1, "{what}: {got:?}");
            }
        }
        let took = began.elapsed();
        stop.store(true, Relaxed);
        let changed: usize = changing.into_iter().map(|c| c.join().unwrap()).sum();
        println!("#10418 {changed} bodies changed in {took:?}: {}", ticks(w));
        assert!(
            changed > 50,
            "SETUP: bodies changed all the while: {changed}"
        );
    });
}

/// Three edits of one creator at once, each of which would be looked at for 60 s: the first by the checker, the others in
/// the line behind it. All three are answered after 8 s, in one tick, and with that nobody looks at them any longer: what
/// a Soul picks up meanwhile has its turn then, not after the look's own end.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the long look is a debug build's only"
)]
fn i10418_a_look_ends_once_its_edit_is_answered_whoever_else_is_answered_then() {
    let env = [("WORLDD_TEST_LOOK_MS", "60000")];
    let (w, im, author, socket, served) = busy_with("i10418-look", 1, &env);
    let _tells = Tells(&w, &served, Instant::now());
    let stool = im.nodes["stool0"];
    let [x, z] = post(0);
    let mut soul = Hand::new(&socket, &w, w.souls[0]);
    goes(&mut soul, &w, [x, z + 1]);
    let mut link = connect_socket(&socket);
    link.set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut burst = Vec::new();
    for sequence in 1..=3 {
        let asked = edit_batch_intent(&w, author, sequence, 0, chairs(&w, &im, 1));
        burst.extend(u32::try_from(asked.len()).unwrap().to_be_bytes());
        burst.extend(asked);
    }
    let sent = Instant::now();
    link.write_all(&burst).unwrap();
    // The checker has the first of them before the stool is asked for.
    std::thread::sleep(Duration::from_secs(1));
    let named = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
    let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
    let got = soul.act("eden:pick_up", body_of(&w, soul.soul), named);
    let took = sent.elapsed();
    println!("#10418 a stool asked for behind three long looks: {got:?} after {took:?}");
    assert_eq!(got.kind, 1, "{got:?}");
    let after = Duration::from_secs(7)..Duration::from_secs(25);
    assert!(
        after.contains(&took),
        "once all three were answered: {took:?}"
    );
    for _ in 0..3 {
        let got = socket_end(&mut link);
        assert_eq!(got.reason, "act.timed-out", "{got:?}");
    }
}

/// Says what the world said, and how long its ticks took, when a test fails.
struct Tells<'a>(&'a Seeded, &'a Served, Instant);

impl Drop for Tells<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!(
                "#10418 failed after {:?}: {}",
                self.2.elapsed(),
                ticks(self.0)
            );
            for line in self.1.lines.try_iter() {
                println!("  {line}");
            }
        }
    }
}

/// Those at work stop when this goes, however the test ends.
struct Stops<'a>(&'a AtomicBool);

impl Drop for Stops<'_> {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

/// Fifty times each: one chair, and 200 close together, put down in one edit and taken away by its undo, while fifty
/// Souls are at work round them; then a chair or its undo each second, for a minute; first with about five seconds of
/// rest between two things each does, then with none. And how long the Souls wait until they have what they pick up, or it
/// lies where they set it down, asked for again until then: the checker has one thread.
#[test]
#[ignore = "a count, in a release build"]
fn i10384_how_often_an_edit_is_refused_in_a_busy_world() {
    let souls = CARRY + GATES + WALK;
    let (w, im, author, socket, _served) = busy("i10384-busy", souls);
    let chairs = chairs(&w, &im, 200);
    let (stop, still) = (AtomicBool::new(false), AtomicBool::new(false));
    let (ready, rest) = (AtomicUsize::new(0), AtomicUsize::new(5_000));
    let deeds = std::sync::Mutex::new(Vec::new());
    let (w, nodes, socket) = (&w, &im.nodes, &socket);
    let (stop, still, ready, rest, deeds) = (&stop, &still, &ready, &rest, &deeds);
    std::thread::scope(|s| {
        let _stops = Stops(stop);
        for k in 0..souls {
            s.spawn(move || {
                let mut soul = Hand::new(socket, w, w.souls[k]);
                let says = |what, at, took, got: &Got| {
                    deeds.lock().unwrap().push(Deed::new(what, at, took, got));
                };
                let [x, z] = if k < CARRY + GATES {
                    post(k)
                } else {
                    // Past the chairs, a metre and more beside them.
                    let n = (k - CARRY - GATES) as i64;
                    [-16, if n % 2 == 0 { 5 } else { -5 }]
                };
                let out = z.signum();
                goes(&mut soul, w, [x, z + out]);
                // Once: it reads the whole log, and thirty that do so before each pick-up leave the world no processor.
                let me = body_of(w, soul.soul);
                ready.fetch_add(1, Relaxed);
                for n in 0.. {
                    // About as long as `rest` says, no two alike, so they do not fall into step.
                    let rests = rest.load(Relaxed) * (50 + (k * 37 + n * 13) % 100) / 100;
                    let until = Instant::now() + Duration::from_millis(rests as u64);
                    while !stop.load(Relaxed) && (still.load(Relaxed) || Instant::now() < until) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    if stop.load(Relaxed) {
                        return;
                    }
                    let there = n % 2 == 0;
                    let at = Instant::now();
                    if k < CARRY {
                        let stool = nodes[format!("stool{k}").as_str()];
                        let round = carries_until_done((&mut soul, me), w, stool, [x, z], there);
                        deeds.lock().unwrap().extend(round);
                    } else if k < CARRY + GATES {
                        let gate = nodes[format!("gate{}", k - CARRY).as_str()];
                        let verb = if there { "eden:open" } else { "eden:close" };
                        let side = if z > 0 {
                            b"front".to_vec()
                        } else {
                            b"back".to_vec()
                        };
                        let side =
                            Value::Array(vec![Value::Bytes(b"side".to_vec()), Value::Bytes(side)]);
                        let got =
                            soul.act(verb, gate, BTreeMap::from([(1, Value::Array(vec![side]))]));
                        says("a gate opened or shut", at, at.elapsed(), &got);
                    } else {
                        let got = goes(&mut soul, w, [if there { 16 } else { -16 }, z]);
                        says("a walk past", at, at.elapsed(), &got);
                    }
                }
            });
        }
        all_there(ready, souls);
        let mut link = connect_socket(socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let (mut version, mut sequence) = (0, 0);
        let mut asks = |bytes: &dyn Fn(u64) -> Vec<u8>| {
            sequence += 1;
            let bytes = bytes(sequence);
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            link.write_all(&length).unwrap();
            link.write_all(&bytes).unwrap();
            socket_end(&mut link)
        };
        let undo = |n, on| asked_intent(w, author, n, on, &Asked::Undo);
        for (ms, pace) in [(5_000, "about 5 s of rest"), (0, "no rest")] {
            rest.store(ms, Relaxed);
            std::thread::sleep(Duration::from_secs(10));
            let quiet = Instant::now();
            std::thread::sleep(Duration::from_secs(30));
            let said = told(&deeds.lock().unwrap(), (quiet, Instant::now()));
            println!("#10384 {pace}, no edit asked, in 30 s:{said}");
            println!("#10384 {pace}, no edit asked: {}", ticks(w));
            for many in [1, chairs.len()] {
                let some = &chairs[..many];
                let (mut placed, mut undone) = (Told::default(), Told::default());
                let from = Instant::now();
                for _ in 0..50 {
                    if !placed.until_done(&mut version, |on| {
                        asks(&|n| edit_batch_intent(w, author, n, on, some.to_vec()))
                    }) || undone.until_done(&mut version, |on| asks(&|n| undo(n, on)))
                    {
                        continue;
                    }
                    // Taken away while everybody stands still, for the next one to have its place; in no count.
                    still.store(true, Relaxed);
                    let began = Instant::now();
                    loop {
                        let got = asks(&|n| undo(n, version));
                        version = version.max(got.version);
                        if got.kind == 1 {
                            break;
                        }
                        let within = began.elapsed() < Duration::from_secs(60);
                        assert!(within, "SETUP: not taken away: {got:?}");
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    still.store(false, Relaxed);
                }
                let to = Instant::now();
                println!("#10384 {pace}, {many} put down: {placed}");
                println!("#10384 {pace}, {many} taken away: {undone}");
                let said = told(&deeds.lock().unwrap(), (from, to));
                println!("#10384 {pace}, meanwhile, in {:?}:{said}", to - from);
                println!("#10384 {pace}, {many}: {}", ticks(w));
            }
            let some = &chairs[..1];
            let (mut placed, mut undone) = (Told::default(), Told::default());
            let (from, mut there) = (Instant::now(), false);
            for k in 0..80 {
                if k >= 60 && !there {
                    break;
                }
                let due = from + Duration::from_secs(k);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                there = if there {
                    !undone.until_done(&mut version, |on| asks(&|n| undo(n, on)))
                } else {
                    placed.until_done(&mut version, |on| {
                        asks(&|n| edit_batch_intent(w, author, n, on, some.to_vec()))
                    })
                };
            }
            let to = Instant::now();
            println!("#10384 {pace}, one a second put down: {placed}");
            println!("#10384 {pace}, one a second taken away: {undone}");
            let said = told(&deeds.lock().unwrap(), (from, to));
            println!("#10384 {pace}, meanwhile, in {:?}:{said}", to - from);
            println!("#10384 {pace}, one a second: {}", ticks(w));
        }
    });
}
