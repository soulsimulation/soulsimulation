//! #11180: a world whose creator's kinds were made in a newer version of it, started in this one. A god defines a
//! table, a stool and a loaf and puts them out; two Souls play at the table, one sits on the stool, one takes a loaf.
//! The world is ended, and its log is written again as a newer version would have left it: each record has a section
//! nobody here knows, the table's a word of a role and words of acts besides, each under the name its bytes give it.
//! Started, the world says so in one line and holds everything it held: things stand and lie where they were, the
//! two are in their game, one sits, one carries. What has a new word is refused by its name; every other act, rising,
//! leaving, moving, removing and undoing it work as before, and each record keeps its bytes. Defined anew, the same
//! record is refused. The stool is of an older revision than the kind's newest, and named all the same.
#![allow(clippy::disallowed_methods, dead_code)]
include!("creator_restart/support.rs");
include!("creator_geometry/actor.rs");

use replica::edit::wire::{Asked, parameters_of};
use replica::kinds::defined;

fn all_parts(w: &Seeded) -> Vec<replica::effects::Part> {
    sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(&r).unwrap())
        .collect()
}

const M: i64 = 1_000_000;
const GAME: &str = "yard:table_activity@";

/// The table as this version takes it: a lamp that two acts put on and out, a host and guests who play round it.
fn table() -> String {
    let role = |need: &str, link: &str| {
        format!(
            r#"{{"need":"{need}","places":{{"in":"here","within_mm":4000}}{}}}"#,
            // Said by the host alone, and `false`, the one thing a role may say of it.
            if link == "host" {
                r#","turns":false"#
            } else {
                ""
            }
        )
    };
    let lit = |to: bool, needs: &str| {
        format!(
            r#"{{"who":"anyone","starts":"act","needs":[{needs}],"steps":[],
            "effects":[{{"change":"set","field":"lit","to":{to}}}]}}"#
        )
    };
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"yard:table","owner":"thing",
        "state":{{"lit":{{"n":28,"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},
        "links":{{"host":{{"n":1,"from":"body","most":2}},"guest":{{"n":2,"from":"body","most":2}}}},
        "slots":{{"top":{{"admits":"thing","most":1,"at_mm":[0,750,300]}}}},
        "geometry":{{"bounds_mm":[900,750,900]}},
        "roles":{{"host":{},"guest":{},"lasts_s":900}},
        "forms":{{"light":{},"put_out":{},"nod":{},"wink":{}}},
        "text":{{"how":"A table to play at."}}}}"#,
        role("required", "host"),
        role("required", "guest"),
        lit(true, ""),
        lit(false, ""),
        lit(
            true,
            r#"{"need":"state","field":"lit","is":false,"says":"how"}"#
        ),
        lit(true, "").replace(r#""change":"set""#, r#""change":"set","event":"winked""#),
    );
    canonical(&text)
}

/// A stool, whose one seat a Soul sits down in and rises from.
fn stool() -> String {
    canonical(
        r#"{"format":"souls-entry/1","kind":"yard:stool","owner":"thing",
        "points":{"front":{"role":"stand","at_mm":[0,0,450]}},
        "slots":{"seat":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,0],"stand":"front"}},
        "geometry":{"bounds_mm":[400,450,400]},
        "forms":{"sit":{"who":"anyone","starts":"act","needs":[{"need":"slot_free","slot":"seat"}],
          "steps":[{"step":"walk_to","point":"seat"},{"step":"sit","slot":"seat"}],
          "effects":[{"change":"reparent","what":"actor","into":"seat","event":"sat"}]}},
        "text":{"how":"A stool to sit on."}}"#,
    )
}

/// A loaf one hand takes.
fn loaf() -> String {
    canonical(
        r#"{"format":"souls-entry/1","kind":"yard:loaf","owner":"thing",
        "points":{"grip":{"role":"grip","at_mm":[0,70,0]}},"geometry":{"bounds_mm":[170,140,100]},
        "forms":{"take":{"who":"anyone","starts":"act","needs":[{"need":"hand","free":true}],"steps":[{"step":"take"}],
          "effects":[{"change":"reparent","what":"this","into":"actor_hand","event":"taken"}]}},
        "motion":{"how":"one_hand"},"loose":{"ever":true},"text":{"how":"A loaf to eat."}}"#,
    )
}

fn canonical(record: &str) -> String {
    let d = defined::read(record.as_bytes(), &|_| false).unwrap_or_else(|e| panic!("{e:?}"));
    String::from_utf8(d.bytes).unwrap()
}

/// The section every record has, and the one a newer version has in its place: as long, and in the same place of its
/// object's order, as each of [`WORDS`].
const SECTION: (&str, &str) = (r#","text":{"#, r#","texu":{"#);
/// The other words of [`table`]: one of the host's role, one of a need, and a change nobody here makes.
const WORDS: [(&str, &str); 3] = [
    (r#""turns":false"#, r#""turnz":false"#),
    (r#""says":"how""#, r#""sayz":"how""#),
    (
        r#"{"change":"set","event":"winked""#,
        r#"{"change":"sew","event":"winked""#,
    ),
];

fn newer(record: &str, words: &[(&str, &str)]) -> String {
    let all = std::iter::once(&SECTION).chain(words);
    all.fold(record.to_owned(), |r, (old, new)| {
        assert_eq!((r.matches(old).count(), old.len()), (1, new.len()), "{old}");
        r.replacen(old, new, 1)
    })
}

/// The name of the activity that `record`'s roles make.
fn game(record: &str) -> String {
    let d = defined::read(record.as_bytes(), &|_| false).unwrap();
    let kinds = worldd::activity_kinds::activity_kinds(&[("yard:table".into(), d.entry)]).unwrap();
    assert_eq!(kinds.len(), 1, "it has an activity");
    kinds[0].name.as_str().to_owned()
}

fn full(record: &str) -> String {
    let d = defined::read(record.as_bytes(), &|_| false).unwrap();
    assert_eq!(d.bytes, record.as_bytes(), "a record keeps its bytes");
    d.full
}

/// The world of `w`, which nobody serves, with each second of `swaps` in every record of its log where the first was.
fn rewritten(w: &Seeded, swaps: &[(String, String)]) {
    // The checkpoint a first start takes is of the world before these kinds: what is rewritten is in the log alone.
    for kept in std::fs::read_dir(w.dir.join("checkpoints")).unwrap() {
        let kept = std::fs::read(kept.unwrap().path()).unwrap();
        for (from, _) in swaps {
            let held = kept.windows(from.len()).any(|x| x == from.as_bytes());
            assert!(!held, "a checkpoint holds {from}");
        }
    }
    let path = w.dir.join("log");
    let log = sim::log::recover(&std::fs::read(&path).unwrap()).unwrap();
    let header = log.header.unwrap();
    let (mut out, mut last) = (header.to_bytes().to_vec(), header.salt);
    let mut swapped = vec![0; swaps.len()];
    for mut record in log.records {
        for ((from, to), n) in swaps.iter().zip(&mut swapped) {
            let (from, to) = (from.as_bytes(), to.as_bytes());
            assert_eq!(from.len(), to.len());
            let mut at = 0;
            while let Some(i) = record[at..].windows(from.len()).position(|x| x == from) {
                record[at + i..at + i + from.len()].copy_from_slice(to);
                at += i + from.len();
                *n += 1;
            }
        }
        last = sim::log::encode_record(&mut out, header.salt, last, &record).unwrap();
    }
    assert!(swapped.iter().all(|n| *n > 0), "{swapped:?}");
    std::fs::write(&path, out).unwrap();
}

fn place(kind: &str, parent: Id, slot: Option<u64>, x: i64) -> Op {
    Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(parent),
        at: Spot {
            slot,
            position: slot.map_or(v3(x, 0, 6 * M), |_| Vec3::ZERO),
            orientation: Quat::IDENTITY,
            support: slot.map_or(
                Support::Surface {
                    surface: parent,
                    height: 0,
                },
                |_| Support::Slot,
            ),
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

fn define(w: &Seeded, record: &str) -> Op {
    let Op::Place {
        name, audience, at, ..
    } = place(&defined::kind().0, w.root, None, 0)
    else {
        unreachable!("a place")
    };
    Op::Place {
        name,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            position: Vec3::ZERO,
            support: Support::None,
            ..at
        },
        audience,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    }
}

/// The served world's god.
struct God {
    ws: Ws,
    actor: Actor,
    sequence: u64,
}

impl God {
    async fn new(socket: &Path, actor: Actor, sequence: u64) -> God {
        let (url, tokens) = gateway(socket, &[actor]).await;
        let ws = sign_in(&url, &tokens[0]).await;
        God {
            ws,
            actor,
            sequence,
        }
    }

    async fn asks(&mut self, w: &Seeded, ops: Vec<Op>) -> Got {
        self.sequence += 1;
        let version = served_copy(w).0.version();
        let bytes = edit_batch_intent(w, self.actor, self.sequence, version, ops);
        send(&mut self.ws, bytes).await.0
    }

    async fn edit(&mut self, w: &Seeded, what: &str, op: Op) -> Option<Id> {
        let got = self.asks(w, vec![op]).await;
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        got.names.get(&1).copied()
    }

    /// Takes back the last edit.
    async fn undo(&mut self, w: &Seeded) {
        self.sequence += 1;
        let i = Intent {
            actor: self.actor,
            verb: Name::new(VERB).unwrap(),
            target: None,
            parameters: parameters_of(&Asked::Undo),
            sequence: self.sequence,
            basis: basis(w.root.scope(), served_copy(w).0.version()),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let got = send(&mut self.ws, encode(&i.to_value()).unwrap()).await.0;
        assert_eq!(got.kind, 1, "undone: {got:?}");
    }
}

fn does(h: &mut Hand, verb: &str, on: Id, first: Option<&str>) -> Got {
    let p = first.map(|n| (1, Value::Text(Name::new(n).unwrap())));
    h.send(verb, on, p.into_iter().collect());
    socket_end(&mut h.s)
}

/// `h` walks to `x`, `z` µm.
fn walks(h: &mut Hand, w: &Seeded, [x, z]: [i64; 2]) {
    h.walk_to(w.ground, v3(x, 0, z));
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "a Soul walks to {x}, {z}: {got:?}");
}

/// The answer to an act the world refuses for `word`, which it doesn't know.
fn refused(got: &Got, what: &str, word: &str) {
    refused_as(got, "newer-version", what);
    assert!(got.detail.contains(word), "{what}: {}", got.detail);
    assert!(got.detail.contains("newer version"), "{}", got.detail);
}

/// A thing as the world holds it: its kind, what it lies on, and whether it is lit.
fn thing(w: &Seeded, id: Id) -> Option<(String, Option<Id>, bool)> {
    let (copy, _) = served_copy(w);
    let state = copy.tree().to_state();
    let n = state.nodes.get(&id)?;
    let parent = copy.tree().node(copy.tree().handle(id)?)?.parent();
    let lit = n.fields.get(&28) == Some(&Value::Uint(1));
    Some((n.kind.as_str().to_owned(), parent, lit))
}

fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !f() {
        assert!(Instant::now() < end, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The games that are on: each activity's node and how many are in it.
fn games(w: &Seeded) -> Vec<(Id, usize)> {
    let state = served_copy(w).0.tree().to_state();
    let all = state.nodes.iter();
    all.filter(|(_, n)| n.kind.as_str().starts_with(GAME))
        .map(
            |(id, n)| match n.fields.get(&replica::activity::F_MEMBERS) {
                Some(Value::Array(m)) => (*id, m.len()),
                _ => (*id, 0),
            },
        )
        .collect()
}

fn hands(socket: &Path, w: &Seeded, scope: Scope, from: &[u64]) -> Vec<Hand> {
    (1..)
        .zip(from)
        .map(|(n, sequence)| {
            let mut h = Hand::new(socket, w, Id::new(scope, n).unwrap());
            h.sequence = *sequence;
            h
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kind_made_in_a_newer_version_is_kept_and_only_what_has_the_new_word_is_refused() {
    let d = scratch("newer");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let body = std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    );
    body.unwrap();
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 4, (5, 5), Some(&entries));
    let (id, actor) = creator(0xd9);
    static_creator(&w, id);
    let socket = d.join("s");
    let process = serve_with(&w, &socket, None);
    process.line("listening ", 120);
    let meta = json::parse(&std::fs::read_to_string(w.dir.join("world.json")).unwrap()).unwrap();
    let scope = meta.get("souls_scope").and_then(json::Value::str).unwrap();
    let scope = Scope(
        replica::encode::from_hex(scope)
            .unwrap()
            .try_into()
            .unwrap(),
    );
    let mut god = God::new(&socket, actor, 0).await;

    let (old, new) = (table(), newer(&table(), &WORDS));
    let (stool, loaf) = (stool(), loaf());
    let (new_stool, new_loaf) = (newer(&stool, &[]), newer(&loaf, &[]));
    for record in [&old, &stool, &loaf] {
        god.edit(&w, "a kind is defined", define(&w, record)).await;
    }
    // The stool's newest revision has no word of a newer version; the stool that stands is of the one before it.
    let bare = stool.replacen(r#","text":{"how":"A stool to sit on."}"#, "", 1);
    assert_ne!(bare, stool);
    god.edit(&w, "a kind is defined again", define(&w, &bare))
        .await;
    let put = place(&full(&old), w.ground, None, 6 * M);
    let at = god.edit(&w, "a table is placed", put).await.unwrap();
    let put = place(&full(&stool), w.ground, None, 9 * M);
    let seat = god.edit(&w, "a stool is placed", put).await.unwrap();
    let mut loaves = Vec::new();
    for put in [
        place(&full(&loaf), at, Some(1), 0),
        place(&full(&loaf), w.ground, None, 12 * M),
    ] {
        loaves.push(god.edit(&w, "a loaf is placed", put).await.unwrap());
    }

    let mut souls = hands(&socket, &w, scope, &[0; 4]);
    let by = [
        [5_000_000, 7_200_000],
        [7_000_000, 7_200_000],
        [9_000_000, 7_200_000],
        [11_600_000, 6 * M],
    ];
    for (h, at) in souls.iter_mut().zip(by) {
        walks(h, &w, at);
    }
    let got = does(
        &mut souls[0],
        "activity:propose",
        w.ground,
        Some(&game(&old)),
    );
    assert_eq!(got.kind, 1, "a game is proposed: {got:?}");
    wait("the game", || games(&w).len() == 1);
    let play = games(&w)[0].0;
    for (h, role) in souls.iter_mut().zip(["yard:host", "yard:guest"]) {
        let got = does(h, "activity:join", play, Some(role));
        assert_eq!(got.kind, 1, "joined as {role}: {got:?}");
    }
    for (n, act, on) in [
        (2, "yard:light", at),
        (2, "yard:sit", seat),
        (3, "yard:take", loaves[1]),
    ] {
        let got = does(&mut souls[n], act, on, None);
        assert_eq!(got.kind, 1, "{act}: {got:?}");
    }
    let bodies: Vec<Id> = souls.iter().map(|h| body_of(&w, h.soul)).collect();
    // What stands where: the lit table, a loaf on it, the stool, who sits on it, and a loaf in somebody's hand.
    let stands = |table: &str, stool: &str, loaf: &str| {
        let on = |record: &str, parent, lit| Some((full(record), Some(parent), lit));
        let things = [
            on(table, w.ground, true),
            on(loaf, at, false),
            on(stool, w.ground, false),
            on(loaf, bodies[3], false),
        ];
        let now = [at, loaves[0], seat, loaves[1]].map(|id| thing(&w, id));
        (now == things && thing(&w, bodies[2]).unwrap().1 == Some(seat))
            .then_some(())
            .ok_or_else(|| format!("{now:?}"))
    };
    wait("all is as it is left", || {
        games(&w) == [(play, 2)] && stands(&old, &stool, &loaf).is_ok()
    });

    // Ended, as a machine ends it, and as a newer version would have left it.
    let asked: Vec<u64> = souls.iter().map(|h| h.sequence).collect();
    let God { ws, sequence, .. } = god;
    drop((souls, ws, process));
    let mut swaps = vec![(game(&old), game(&new))];
    for (was, is) in [(&old, &new), (&stool, &new_stool), (&loaf, &new_loaf)] {
        swaps.extend([(was.clone(), is.clone()), (full(was), full(is))]);
    }
    rewritten(&w, &swaps);
    let process = serve_with(&w, &socket, None);
    let said = process.line("kinds with words this version doesn't know: ", 120);
    for words in [
        "yard:table (texu, roles.host.turnz, forms.nod.needs.0.sayz, 1 more)",
        "yard:stool (texu)",
        "yard:loaf (texu)",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    process.line("listening ", 120);
    // What a start can't hold ends at its first ticks: a second on, all of it is there.
    std::thread::sleep(Duration::from_secs(1));
    stands(&new, &new_stool, &new_loaf).expect("all of it is where it was");
    assert_eq!(games(&w), [(play, 2)], "the two are in their game");
    let records = |w: &Seeded| -> Vec<(String, String)> {
        let all = defined::nodes(served_copy(w).0.tree()).into_iter();
        all.map(|(_, full, b)| (full, String::from_utf8(b).unwrap()))
            .collect()
    };
    let held = records(&w);
    for record in [&new, &new_stool, &new_loaf] {
        assert!(held.contains(&(full(record), record.clone())), "{held:?}");
    }

    // Each act but those with the word, and the role that has it.
    let mut souls = hands(&socket, &w, scope, &asked);
    let h = &mut souls[2];
    h.send_to("eden:rise", None, BTreeMap::new());
    let got = socket_end(&mut h.s);
    assert_eq!(got.kind, 1, "up from the stool: {got:?}");
    walks(h, &w, [6 * M, 6_850_000]);
    let got = does(h, "yard:put_out", at, None);
    assert_eq!(got.kind, 1, "put out: {got:?}");
    let got = does(h, "yard:nod", at, None);
    refused(&got, "a need with a new word", "forms.nod.needs.0.sayz");
    let got = does(h, "yard:wink", at, None);
    refused(&got, "a new change", "forms.wink.effects.0.change.sew");
    let got = does(h, "activity:join", play, Some("yard:host"));
    refused(&got, "a role with a new word", "roles.host.turnz");
    let out = Some((full(&new), Some(w.ground), false));
    assert_eq!(thing(&w, at), out, "put out, and no more");
    let got = does(h, "activity:join", play, Some("yard:guest"));
    assert_eq!(got.kind, 1, "the other role is taken: {got:?}");
    wait("three in the game", || games(&w) == [(play, 3)]);
    for h in &mut souls[..3] {
        let got = does(h, "activity:leave", play, None);
        assert_eq!(got.kind, 1, "left: {got:?}");
    }
    wait("the game is over", || games(&w).iter().all(|g| g.1 == 0));
    for (act, on) in [("yard:take", loaves[0]), ("yard:sit", seat)] {
        let got = does(&mut souls[2], act, on, None);
        assert_eq!(got.kind, 1, "{act}: {got:?}");
    }
    let whose = thing(&w, loaves[0]).unwrap().1;
    assert_eq!(whose, Some(bodies[2]), "the loaf is in their hand");
    let sits = thing(&w, bodies[2]).unwrap().1;
    assert_eq!(sits, Some(seat), "and they sit again");

    // The creator goes on with it: another is placed, moved, removed and brought back.
    let mut god = God::new(&socket, actor, sequence).await;
    let put = place(&full(&new), w.ground, None, 15 * M);
    let two = god.edit(&w, "another is placed", put).await.unwrap();
    let to = match place(&full(&new), w.ground, None, 17 * M) {
        Op::Place { at, .. } => Op::Move {
            node: Ref::Node(two),
            at,
        },
        _ => unreachable!("a place"),
    };
    god.edit(&w, "and moved", to).await;
    let node = Ref::Node(two);
    god.edit(&w, "and removed", Op::Remove { node }).await;
    assert_eq!(thing(&w, two), None);
    god.undo(&w).await;
    let tables = |w: &Seeded| {
        let state = served_copy(w).0.tree().to_state();
        let all = state
            .nodes
            .values()
            .filter(|n| n.kind.as_str() == full(&new));
        all.count()
    };
    assert_eq!(tables(&w), 2, "and back");
    // Defined anew, by hand or from a file, the record is what it always was: refused.
    let again = new.replacen("yard:table", "yard:bench", 1);
    let got = god.asks(&w, vec![define(&w, &again)]).await;
    refused_as(&got, "kind.invalid", "the record defined anew");
    assert!(got.detail.contains("texu"), "{}", got.detail);

    // And started once more, nothing of it is less.
    drop((souls, god.ws, process));
    let process = serve_with(&w, &socket, None);
    process.line(
        "kinds with words this version doesn't know: yard:table ",
        120,
    );
    process.line("listening ", 120);
    assert_eq!((tables(&w), records(&w)), (2, held));
    drop(process);

    // A release's rehearsal of this build on a copy of the world says the same.
    let canary = supervisor::deploy::Canary {
        window: Duration::from_millis(100),
        start_within: Duration::from_secs(120),
        answer_within: Duration::from_secs(5),
        every: Duration::from_millis(50),
    };
    let copy = w.dir.with_extension("copy");
    let mut probe = supervisor::deploy::Probe::Ask(0);
    let build = Path::new(env!("CARGO_BIN_EXE_worldd"));
    let r = supervisor::deploy::rehearse(build, &w.dir, &copy, 0, &canary, &mut probe);
    let _ = std::fs::remove_dir_all(&copy);
    let named = r.expect("rehearsed").newer_words.expect("kinds named");
    for kind in ["yard:table (", "yard:stool (", "yard:loaf ("] {
        assert!(named.contains(kind), "{kind}: {named}");
    }
}
