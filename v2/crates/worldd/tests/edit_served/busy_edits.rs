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
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tiles: Vec<String> = (-4..4)
        .flat_map(|z| (-4..4).map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let kinds: Vec<String> = ["chair", "stool", "field_gate"]
        .iter()
        .zip(["c1", "c2", "c3"])
        .map(|(k, hash)| {
            let hash = hash.repeat(32);
            format!(r#"{{"ref":"core-{k}@1","hash":"{hash}","name":"eden:{k}","form":"point"}}"#)
        })
        .collect();
    let thing = |id: String, k: &str, [x, z]: [i64; 2], solid: [i64; 3]| {
        let [w, d, h] = solid;
        format!(
            r#"{{"id":"{id}","def":"core-{k}@1","ref":"core-{k}@1","parent":null,
            "pose":[{x}000,0,{z}000,0],"world":[{x}000,0,{z}000,0],"scale_ppm":1000000,"name":"{id}",
            "entry":"eden:{k}","solids":[[0,0,{w},{d},0,0,{h}]]}}"#
        )
    };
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
    let text = yard();
    let d = scratch(name);
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &text, souls as u64, (-50, -50), Some(&entries));
    let im = import_eden::load(&text).unwrap();
    let author = creator(0xda);
    static_creator(&w, author.0);
    if let Some(bodies) = bodies {
        std::fs::write(w.dir.join("bodies.json"), bodies).unwrap();
    }
    let socket = d.join("s");
    let served = serve_env(&w, &socket, None, env);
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

// ------------------------------------------------------------------ a reader's own programs, on a trial branch only

/// Chairs in rows of [`ROW`], 1.5 m apart, so a Soul walks between any two: where chair `n` stands, mm.
const ROW: i64 = 16;
const FIELD: i64 = ROW * ROW;
fn rd_spot(n: i64) -> [i64; 2] {
    [(n % ROW) * 1_500 - 11_250, (n / ROW) * 1_500 - 46_250]
}

/// A field of chairs, as many as one edit may hold.
fn rd_field(w: &Seeded, im: &import_eden::Import) -> Vec<Op> {
    let mut all = chairs(w, im, FIELD as usize);
    for (n, op) in all.iter_mut().enumerate() {
        let Op::Place { at, .. } = op else {
            unreachable!()
        };
        let [x, z] = rd_spot(n as i64);
        at.position = v3(x * 1_000, 0, z * 1_000);
    }
    all
}

/// `soul` walks to `[x, z]`, mm.
fn rd_to(soul: &mut Hand, w: &Seeded, [x, z]: [i64; 2]) -> Got {
    soul.walk_to(w.ground, v3(x * 1_000, 0, z * 1_000));
    socket_end(&mut soul.s)
}

/// From the whole log, tick by tick: nobody on the ground stands in a chair that is there, and nobody sits on one that is
/// not. Who sat on a chair, or is about to, is beside that one nearer than others for a while (within five seconds, and
/// while it is the same chair, never taken away meanwhile). Gives how near each body came to a chair, mm, and how many
/// chairs are there at the end.
fn rd_nobody_in_a_chair(w: &Seeded, ids: &[Id]) -> (BTreeMap<Id, i64>, usize) {
    use replica::effects::{Body, Change};
    let spots: BTreeMap<Id, [i64; 2]> = (ids.iter().enumerate())
        .map(|(n, id)| (*id, rd_spot(n as i64 % FIELD)))
        .collect();
    let mut there: BTreeMap<Id, usize> = BTreeMap::new();
    let mut at: BTreeMap<Id, replica::pose::Pose> = BTreeMap::new();
    let (mut nearest, mut parts, mut turned) = (BTreeMap::new(), 0, 0);
    // Who sat where at which part; and who was near which chair, since when it was there: judged at the end.
    let mut sat: Vec<(Id, Id, usize)> = Vec::new();
    let mut near: Vec<(Id, Id, usize, usize, i64, replica::pose::Pose)> = Vec::new();
    for p in logged_all(w) {
        parts += 1;
        let before = there.len();
        for e in &p.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                match &c.change {
                    Change::Create { node, .. } if spots.contains_key(node) => {
                        there.insert(*node, parts);
                    }
                    Change::Remove { node } => {
                        there.remove(node);
                    }
                    _ => {}
                }
            }
        }
        turned += usize::from(before != there.len());
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                at.insert(b, pose);
            }
        }
        for (b, pose) in &at {
            let on = pose.frame.node;
            if spots.contains_key(&on) {
                assert!(there.contains_key(&on), "part {parts}: {b:?} sits on no chair");
                sat.push((*b, on, parts));
                continue;
            }
            if on != w.ground {
                continue;
            }
            let [x, z] = [pose.position.x / 1_000, pose.position.z / 1_000];
            for (c, since) in &there {
                let [cx, cz] = spots[c];
                let off = [
                    ((x - cx).abs() - 220).max(0),
                    ((z - cz).abs() - 209).max(0),
                ];
                let off = (off[0] * off[0] + off[1] * off[1]).isqrt();
                if off < 200 {
                    near.push((*b, *c, parts, *since, off, *pose));
                } else {
                    let least = nearest.entry(*b).or_insert(off);
                    *least = off.min(*least);
                }
            }
        }
    }
    let (mut own, mut wrong) = (0, Vec::new());
    for (b, c, part, since, off, pose) in near {
        let its = |(who, on, then): &(Id, Id, usize)| {
            (*who, *on) == (b, c) && then.abs_diff(part) <= 100 && *then >= since
        };
        if sat.iter().any(its) {
            own += 1;
            continue;
        }
        let least = nearest.entry(b).or_insert(off);
        *least = off.min(*least);
        if off < 150 {
            wrong.push(format!(
                "part {part}: {} is {off} mm from the chair at {:?}, there since part {since}: {:?}",
                replica::world_model::show(b),
                spots[&c],
                pose.position
            ));
        }
    }
    println!(
        "RD {parts} parts read, the field changed {turned} times; {own} times somebody was beside the chair they sit on"
    );
    assert!(wrong.is_empty(), "{} times: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    (nearest, there.len())
}

/// The creator's line to the world.
struct Maker<'a> {
    link: UnixStream,
    w: &'a Seeded,
    author: Actor,
    sequence: u64,
    version: u64,
    said: BTreeMap<String, usize>,
    took: Vec<Duration>,
}

impl Maker<'_> {
    fn sends(&mut self, ops: Option<&[Op]>, asked: &Asked) {
        self.sequence += 1;
        let (w, author, n, on) = (self.w, self.author, self.sequence, self.version);
        let bytes = match ops {
            Some(ops) => edit_batch_intent(w, author, n, on, ops.to_vec()),
            None => asked_intent(w, author, n, on, asked),
        };
        let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
        self.link.write_all(&length).unwrap();
        self.link.write_all(&bytes).unwrap();
    }

    /// Asked until it is done.
    fn does(&mut self, what: &str, ops: Option<&[Op]>, asked: &Asked) -> Got {
        let began = Instant::now();
        loop {
            let sent = Instant::now();
            self.sends(ops, asked);
            let got = socket_end(&mut self.link);
            self.version = self.version.max(got.version);
            if got.kind == 1 {
                *self.said.entry(format!("{what}: done")).or_default() += 1;
                self.took.push(sent.elapsed());
                return got;
            }
            let why: String = got.detail.chars().take(60).collect();
            let n = self.said.entry(format!("{what}: {}", got.reason)).or_default();
            *n += 1;
            if *n <= 3 {
                println!("RD {what}: {} ({why}) after {:?}", got.reason, sent.elapsed());
            }
            let broken = [
                "edit.failed",
                "edit.unchecked",
                "edit.map-unchecked",
                "edit.class-unchecked",
                "edit.unsafe-check",
                "edit.not-the-creator",
                "edit.node-missing",
            ];
            assert!(!broken.contains(&&*got.reason), "{what}: {got:?}");
            let within = began.elapsed() < Duration::from_secs(90);
            assert!(within, "{what}: never done: {:?}", self.said);
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

fn rd_maker<'a>(w: &'a Seeded, socket: &Path, author: Actor) -> Maker<'a> {
    let link = connect_socket(socket);
    link.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    Maker {
        link,
        w,
        author,
        sequence: 0,
        version: 0,
        said: BTreeMap::new(),
        took: Vec::new(),
    }
}

/// How many of the chairs are there.
fn rd_there(w: &Seeded, ids: &[Id]) -> usize {
    let copy = served_copy(w).0;
    ids.iter().filter(|id| copy.tree().handle(**id).is_some()).count()
}

/// The largest edit there can be: 256 racks with 15 things in each, 4,096 nodes, taken away by one edit and brought back,
/// undo and redo in turn, while four Souls walk between them; then the world starts again from its log. Beside it the
/// same with 256 chairs. How long the world's steps were, from its own count.
#[test]
#[ignore = "a measure, in a release build"]
fn rd_the_largest_edit_there_can_be() {
    use replica::kinds::defined;
    let (w, im, author, socket, served) = busy("rd-largest", 4);
    let places: Vec<String> = (0..15).map(|n| format!("[0,{},0]", 700 * n)).collect();
    let rack = format!(
        r#"{{"format":"souls-entry/1","kind":"reader:rack","owner":"thing",
        "slots":{{"on":{{"admits":"thing","most":15,"at_mm":[0,0,0],"places_mm":[{}]}}}}}}"#,
        places.join(",")
    );
    let item = r#"{"format":"souls-entry/1","kind":"reader:item","owner":"thing",
        "points":{"left":{"role":"grip","at_mm":[0,300,-250]},"right":{"role":"grip","at_mm":[0,300,250]}},
        "geometry":{"bounds_mm":[500,600,500]},"motion":{"how":"two_hands"},"loose":{"ever":true}}"#;
    let full = |record: &str| {
        Name::new(&defined::read(record.as_bytes(), &|_| false).unwrap().full).unwrap()
    };
    let mut maker = rd_maker(&w, &socket, author);
    for record in [rack.as_str(), item] {
        let define = Op::Place {
            name: 1,
            kind: Name::new(&defined::kind().0).unwrap(),
            parent: Ref::Node(w.root),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
        };
        maker.does("a kind defined", Some(&[define]), &Asked::Undo);
    }
    let count = |ids: &[Id]| rd_there(&w, ids);
    // Sixteen racks with all that is on them are one edit of 256 operations.
    let (mut racks, mut items): (Vec<Id>, Vec<Id>) = (Vec::new(), Vec::new());
    for part in 0..16_i64 {
        let mut ops = Vec::new();
        for k in 0..16_i64 {
            let [x, z] = rd_spot(16 * part + k);
            let at = |slot, position, support| Spot {
                slot,
                position,
                orientation: Quat::IDENTITY,
                support,
            };
            let on = Support::Surface {
                surface: w.ground,
                height: 0,
            };
            let name = 1 + 16 * k as u64;
            ops.push(Op::Place {
                name,
                kind: full(&rack),
                parent: Ref::Node(w.ground),
                at: at(None, v3(x * 1_000, 0, z * 1_000), on),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            });
            for n in 0..15_i64 {
                ops.push(Op::Place {
                    name: name + 1 + n as u64,
                    kind: full(item),
                    parent: Ref::New(name),
                    at: at(Some(1), v3(0, 700_000 * n, 0), Support::Slot),
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                });
            }
        }
        let got = maker.does("sixteen racks put down", Some(&ops), &Asked::Undo);
        for (name, id) in &got.names {
            if name % 16 == 1 { racks.push(*id) } else { items.push(*id) }
        }
    }
    println!("RD {} racks, {} things on them: {:?}", count(&racks), count(&items), maker.took);
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        let _stops = Stops(&stop);
        for k in 0..4_i64 {
            let (w, socket, stop) = (&w, &socket, &stop);
            s.spawn(move || {
                let mut soul = Hand::new(socket, w, w.souls[k as usize]);
                let (mut n, mut done) = (0, 0);
                while !stop.load(Relaxed) {
                    n += 1;
                    let x = if n % 2 == 0 { -14_000 } else { 14_000 };
                    let z = rd_spot(ROW * (2 + 3 * k))[1] + 750;
                    done += usize::from(rd_to(&mut soul, w, [x, z]).kind == 1);
                }
                println!("RD Soul {k}: {done} of {n} walks done");
            });
        }
        std::thread::sleep(Duration::from_secs(15));
        println!("RD before: {}", ticks(&w));
        let mut many = 256;
        for n in 0..9 {
            let taken: Vec<Op> = (racks[..many].iter())
                .map(|id| Op::Remove {
                    node: Ref::Node(*id),
                })
                .collect();
            let (what, ops, asked) = match n {
                0 => ("taken", Some(&taken[..]), Asked::Undo),
                n if n % 2 == 1 => ("brought back", None, Asked::Undo),
                _ => ("taken again", None, Asked::Redo),
            };
            let mut tries = 0;
            let got = loop {
                tries += 1;
                let sent = Instant::now();
                maker.sends(ops, &asked);
                let got = socket_end(&mut maker.link);
                maker.version = maker.version.max(got.version);
                let took = sent.elapsed();
                if got.kind == 1 || tries <= 2 {
                    println!("RD {what}, try {tries}: {} {} {} after {took:?}", got.kind, got.reason, got.detail);
                }
                if got.kind == 1 || tries == 40 || got.reason == "edit.too-many-nodes" {
                    break got;
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            if got.reason == "edit.too-many-nodes" && n == 0 {
                many = 255;
                let taken = &taken[..many];
                let sent = Instant::now();
                maker.does("255 taken", Some(taken), &Asked::Undo);
                println!("RD 255 taken after {:?}", sent.elapsed());
            }
            std::thread::sleep(Duration::from_secs(7));
            let (r, i) = (count(&racks[..many]), count(&items));
            println!("RD {what}: {r} racks and {i} things there: {}", ticks(&w));
            assert!((r, i) == (0, 15 * (256 - many)) || (r, i) == (many, 3_840), "all of it or none");
        }
        let field: Vec<Op> = (rd_field(&w, &im).into_iter())
            .map(|mut op| {
                if let Op::Place { at, .. } = &mut op {
                    at.position.x += 40_000_000;
                }
                op
            })
            .collect();
        let got = maker.does("chairs put down", Some(&field), &Asked::Undo);
        let chairs: Vec<Op> = (got.names.values())
            .map(|id| Op::Remove {
                node: Ref::Node(*id),
            })
            .collect();
        std::thread::sleep(Duration::from_secs(7));
        println!("RD 256 chairs put down: {}", ticks(&w));
        for n in 0..4 {
            let (ops, asked) = match n {
                0 => (Some(&chairs[..]), Asked::Undo),
                n if n % 2 == 1 => (None, Asked::Undo),
                _ => (None, Asked::Redo),
            };
            let sent = Instant::now();
            maker.does("256 chairs", ops, &asked);
            let took = sent.elapsed();
            std::thread::sleep(Duration::from_secs(7));
            println!("RD 256 chairs, {n}: {took:?}: {}", ticks(&w));
        }
    });
    println!("RD said: {:?}", maker.said);
    rd_nobody_in_a_chair(&w, &racks);
    let before = (count(&racks), count(&items));
    drop(maker);
    drop(served);
    let sent = Instant::now();
    let served = serve_env(&w, &socket, None, &[]);
    served.line("listening ", 120);
    assert_eq!((count(&racks), count(&items)), before);
    let got = rd_to(&mut Hand::new(&socket, &w, w.souls[0]), &w, [-20_000, -20_000]);
    println!("RD started again in {:?}; a walk after it: {} {}", sent.elapsed(), got.kind, got.reason);
}
