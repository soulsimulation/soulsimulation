//! What was hidden stays hidden, from one start of a world to the next: a mug in a closed chest, and the cards of a hand,
//! its player's alone. Asked at each start are another Soul's copy, its player's, the creator's, the public stream and the
//! saved history. And a world whose entries are all there goes out as they say and no other way.
use super::closed_links::Client;
use super::closed_public::{bundles, reader};
use super::field_audience::{held, record_of};
use super::*;
use std::collections::BTreeSet;

const CARDS: u64 = 28;
/// The grinder's coffee, everyone's to see.
const GROUNDS: u64 = 29;
/// The rules a world keeps for its next start, and the record of a public stream begun anew.
const RULES: &str = "entries.shown";
const ANEW: &str = "stream-anew";

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let to = to.join(e.file_name());
        match e.path().is_dir() {
            true => copy(&e.path(), &to),
            false => std::fs::copy(e.path(), &to).map(|_| ()).unwrap(),
        }
    }
}

/// The library's files `of`, in one folder.
fn library(at: &Path, of: &[&str]) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::create_dir_all(at).unwrap();
    for file in of {
        let from = root.join(file);
        std::fs::copy(&from, at.join(from.file_name().unwrap())).unwrap();
    }
    at.to_owned()
}

/// What `s` said until it listened.
fn said(s: &Served) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(300);
    let mut out = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let line = s.lines.recv_timeout(left).expect("the world listens");
        let last = line.starts_with("listening ");
        out.push(line);
        if last {
            return out;
        }
    }
}

/// The ids of the nodes `c`'s copy has records of.
fn nodes(c: &Client) -> BTreeSet<Id> {
    let id = |r: &Vec<u8>| match decode(r).ok()?.value {
        Value::Map(m) => replica::effects::read_id(m.get(&1)?).ok(),
        _ => None,
    };
    c.records().values().flatten().filter_map(id).collect()
}

/// A world with a mug in a chest, a hand its player holds and a grinder that takes the nearest mug, from start to start.
struct Starts {
    w: Seeded,
    bucket: PathBuf,
    god: Actor,
    mug: Id,
    hand: Id,
    grinder: Id,
    /// The answer of a grinder with no mug near.
    no_mug: Option<(String, String)>,
    /// What stands on a floor or in a room.
    housed: BTreeSet<Id>,
    starts: u64,
    version: u64,
    /// When each start's own edit was made.
    times: Vec<i64>,
}

impl Starts {
    fn file(&self, name: &str) -> PathBuf {
        self.w.dir.join(name)
    }

    /// One start: the creator puts up a wall in it, and then `cards` says whether the hand's player is shown its cards.
    /// Nobody but the creator is shown the mug, and nobody else the cards. With `grinds`, the grinder has its entry, and
    /// finds no mug. The world runs on until what is given back is dropped.
    async fn start(&mut self, what: &str, cards: bool, grinds: bool) -> Served {
        self.starts += 1;
        let n = self.starts;
        let what = format!("start {n}, {what}");
        let socket = self.w.dir.with_file_name(format!("s{n}"));
        let s = serve_env(
            &self.w,
            &socket,
            Some(&self.bucket),
            &[("SOULS_STREAM_KEEPS", "1")],
        );
        let lines = said(&s);
        for l in lines.iter().filter(|l| l.contains(RULES)) {
            println!("{what}: {l}");
        }
        let w = &self.w;
        let (url, tokens) = gateway(&socket, &[self.god]).await;
        let mut ws = sign_in(&url, &tokens[0]).await;
        let mut sequence = 100 * n;
        let got = loop {
            sequence += 1;
            let up = wall(w, (-30 + 2 * n as i64) * M, 20 * M);
            let intent = edit_intent(w, self.god, sequence, self.version, up);
            let (got, _) = send(&mut ws, intent).await;
            self.version = self.version.max(got.version);
            if got.reason != "edit.stale" || sequence > 100 * n + 9 {
                break got;
            }
        };
        assert_eq!(got.kind, 1, "{what}: a wall: {got:?}");
        let log = logged(w);
        let at = log.iter().flat_map(|p| &p.effects).last().unwrap();
        let at = at.envelope.at;
        self.times.push(at);

        let (player, other) = (Actor::Soul(w.souls[0]), Actor::Soul(w.souls[1]));
        let seven = Some(Value::Uint(7));
        for (who, sees_mug, sees_cards) in [
            (self.god, true, true),
            (player, false, cards),
            (other, false, false),
        ] {
            let mug = record_of(w, &socket, who, self.mug).is_some();
            assert_eq!(mug, sees_mug, "{what}: the mug in the copy of {who:?}");
            let cards = held(w, &socket, who, self.hand, CARDS);
            let expected = seven.clone().filter(|_| sees_cards);
            assert_eq!(cards, expected, "{what}: the cards in the copy of {who:?}");
        }
        let mut hand = Hand::new(&socket, w, w.souls[1]);
        hand.sequence = 100 * n;
        let got = hand.act("eden:dose", self.grinder, BTreeMap::new());
        assert_eq!(got.kind, 2, "{what}: a grinder with no mug near: {got:?}");
        println!("{what}: the grinder: {} {}", got.reason, got.detail);
        if grinds {
            let answer = (got.reason, got.detail);
            let first = self.no_mug.get_or_insert_with(|| answer.clone());
            assert_eq!(*first, answer, "{what}: a grinder with no mug near");
        }
        let mut c = Client::new(&socket, other);
        c.sync();
        let seen = nodes(&c);
        let missing: Vec<&Id> = self.housed.difference(&seen).collect();
        assert!(
            missing.is_empty(),
            "{what}: in view in a house: {missing:?}"
        );

        let (mut public, parts, count) = reader(w, at);
        assert!(
            !public.holds(self.mug).unwrap(),
            "{what}: a public baseline"
        );
        for n in 0..count {
            public
                .play(&std::fs::read(parts.join(n.to_string())).unwrap())
                .expect("the public reader plays it");
            assert!(!public.holds(self.mug).unwrap(), "{what}: public part {n}");
        }
        println!(
            "{what}: the public has {count} parts of its generation; {}",
            std::fs::read_to_string(self.file(ANEW)).unwrap_or_default()
        );
        s
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_hidden_stays_hidden_from_start_to_start() {
    let d = scratch("shown");
    let entries = library(
        &d.join("entries"),
        &[
            "body/humanoid.json",
            "storage/chest.json",
            "food/coffee_mug.json",
            "food/coffee_grinder.json",
            "games/card_table.json",
            "games/card_hand.json",
            "games/table_hand.json",
        ],
    );
    let facts = testworld::generate(1, 40).unwrap().text;
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&entries));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve_env(&w, &socket, Some(&bucket), &[("SOULS_STREAM_KEEPS", "1")]);
    let lines = said(&s);
    assert!(!lines.iter().any(|l| l.contains(RULES)), "{lines:?}");
    let (at_first, rules) = served_copy(&w);
    let tree = at_first.tree();
    let housed: BTreeSet<Id> = {
        let mut out = BTreeSet::new();
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let kids = tree.children(h).unwrap_or_default();
            todo.extend(kids);
            let node = tree.node(h).unwrap();
            let kind = replica::world_model::plain(node.kind().as_str());
            if [import_eden::FLOOR, import_eden::ROOM].contains(&kind) {
                out.extend(kids.iter().map(|k| tree.node(*k).unwrap().id()));
            }
        }
        out
    };
    assert!(
        housed.len() > 10,
        "things in the test world's houses: {}",
        housed.len()
    );
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (chest, mug) = (pinned("eden:chest"), pinned("eden:coffee_mug"));
    let inside = *rules.kinds[chest.as_str()].slots.keys().next().unwrap();
    let place = |name: u64, kind: Name, parent: Ref, slot: Option<u64>, x: i64, z: i64| Op::Place {
        name,
        kind,
        parent,
        at: Spot {
            slot,
            position: slot.map_or(v3(x, 0, z), |_| Vec3::ZERO),
            orientation: Quat::IDENTITY,
            support: slot.map_or(
                Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
                |_| Support::Slot,
            ),
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let ground = || Ref::Node(w.ground);
    let ops = vec![
        place(1, chest, ground(), None, -36 * M, 26 * M),
        place(
            2,
            pinned("eden:card_table"),
            ground(),
            None,
            -30 * M,
            26 * M,
        ),
        place(
            3,
            pinned("eden:card_hand"),
            ground(),
            None,
            -30 * M,
            27_600_000,
        ),
        place(
            4,
            pinned("eden:coffee_grinder"),
            ground(),
            None,
            -34 * M,
            28 * M,
        ),
    ];
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let (got, _) = send(&mut ws, edit_batch_intent(&w, god, 1, 0, ops)).await;
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let (chest, hand, grinder) = (got.names[&1], got.names[&3], got.names[&4]);
    let op = place(1, mug, Ref::Node(chest), Some(inside), 0, 0);
    let (got, _) = send(&mut ws, edit_intent(&w, god, 2, got.version, op)).await;
    assert_eq!(got.kind, 1, "a mug in the chest: {got:?}");
    let (mug, mut version) = (got.names[&1], got.version);
    let mut other = Hand::new(&socket, &w, w.souls[1]);
    other.walk_to(w.ground, v3(-35 * M, 0, 30 * M));
    let got = socket_end(&mut other.s);
    assert_eq!(got.kind, 1, "walks: {got:?}");
    let mut player = Hand::new(&socket, &w, w.souls[0]);
    player.walk_to(w.ground, v3(-30_300_000, 0, 28 * M));
    let got = socket_end(&mut player.s);
    assert_eq!(got.kind, 1, "walks: {got:?}");
    let got = player.act("eden:take_up", hand, BTreeMap::new());
    assert_eq!(got.kind, 1, "takes the hand up: {got:?}");
    let mut sequence = 2;
    let got = loop {
        sequence += 1;
        let op = Op::Set {
            node: Ref::Node(hand),
            field: CARDS,
            to: Value::Uint(7),
        };
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, version, op)).await;
        version = version.max(got.version);
        if got.reason != "edit.stale" || sequence > 20 {
            break got;
        }
    };
    assert_eq!(got.kind, 1, "seven cards: {got:?}");
    // The creator grinds: the grinder waits for a mug.
    let got = loop {
        sequence += 1;
        let op = Op::Set {
            node: Ref::Node(grinder),
            field: GROUNDS,
            to: Value::Uint(1),
        };
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, version, op)).await;
        version = version.max(got.version);
        if got.reason != "edit.stale" || sequence > 40 {
            break got;
        }
    };
    assert_eq!(got.kind, 1, "grounds in the grinder: {got:?}");
    let first = std::fs::read_to_string(w.dir.join(RULES)).unwrap();
    drop((ws, player, other, s));

    let mut a = Starts {
        w,
        bucket,
        god,
        mug,
        hand,
        grinder,
        no_mug: None,
        housed,
        starts: 0,
        version,
        times: Vec::new(),
    };
    let (set, whole) = (a.file("entries"), d.join("whole"));
    copy(&set, &whole);
    let files = ["eden.chest.json", "eden.card_hand.json"].map(|f| set.join(f));

    a.start("every entry", true, true).await;
    for f in &files {
        let half = std::fs::read(f).unwrap();
        std::fs::write(f, &half[..half.len() / 2]).unwrap();
    }
    a.start("two entries cut", true, true).await;
    for f in &files {
        std::fs::remove_file(f).unwrap();
    }
    a.start("two entries gone", true, true).await;
    a.start("two entries gone, again", true, true).await;
    std::fs::remove_dir_all(&set).unwrap();
    a.start("no entries", true, false).await;
    assert_eq!(std::fs::read_to_string(a.file(RULES)).unwrap(), first);
    assert!(!a.file(ANEW).exists(), "one public stream through it all");

    // The same with no rules kept: nobody but the creator is shown more than before.
    std::fs::remove_file(a.file(RULES)).unwrap();
    a.start("no entries, no rules kept", false, false).await;
    copy(&whole, &set);
    a.start("every entry again", true, true).await;
    assert_eq!(std::fs::read_to_string(a.file(RULES)).unwrap(), first);
    std::fs::remove_file(a.file(RULES)).unwrap();
    for f in &files {
        std::fs::write(f, "{").unwrap();
    }
    a.start("two entries cut, no rules kept", false, true).await;
    for f in &files {
        std::fs::remove_file(f).unwrap();
    }
    // The history is saved while the world runs.
    let _s = a
        .start("two entries gone, their rules kept", false, true)
        .await;

    let last = *a.times.last().unwrap();
    let (told, _, held) = bundles(&a.w, last, a.mug, &a.times);
    assert_eq!(held, vec![false; a.times.len()], "{}", told.place);
    let named = told.naming(a.mug, i64::MIN / 2, i64::MAX / 2);
    assert!(named.is_empty(), "{named:?}");
    assert!(told.entries.len() > a.times.len());
    let rows = public_rows(&a.w);
    assert!(rows.iter().all(|r| r.node != a.mug), "{rows:?}");
}

/// What a world sends: a Soul's copy and the creator's, each record by its hash, and the first public baseline.
#[derive(PartialEq)]
struct Sent {
    soul: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    creator: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    public: Vec<u8>,
}

/// What the world of `w` sends in the same second of its own time, served by `program`.
fn sent(program: &Path, w: &Seeded, socket: &Path, god: Actor) -> Sent {
    let s = serve_by(program, w, socket, None, &[], &[("WORLDD_TEST_CLOCK", "1")]);
    on_test_clock(w, socket);
    let lines = said(&s);
    assert!(!lines.iter().any(|l| l.contains(RULES)), "{lines:?}");
    pass(w, Duration::from_secs(1));
    let records = |actor: Actor| {
        let mut c = Client::new(socket, actor);
        c.sync();
        c.records()
    };
    let (soul, creator) = (records(Actor::Soul(w.souls[1])), records(god));
    let end = Instant::now() + Duration::from_secs(120);
    let public = loop {
        let world = std::fs::read_to_string(w.dir.join("views/world.json"));
        let at = world.ok().and_then(|text| {
            let stream = json::parse(&text).unwrap();
            let folder = w.dir.join(stream.get("stream")?.str()?).join("g");
            let first = std::fs::read_dir(folder).ok()?.flatten().next()?;
            std::fs::read(first.path().join("baseline")).ok()
        });
        match at {
            Some(bytes) => break bytes,
            None => assert!(Instant::now() < end, "a public baseline"),
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    Sent {
        soul,
        creator,
        public,
    }
}

/// The world of `facts` with the `entries`, every one of which is there: at its first start and the next, a Soul is sent
/// each record the creator is, but what the entries alone keep from it. With the `worldd` of the build before in
/// `MADE_WORLDD`: that one sends the same records and the same public baseline, byte for byte. With an earlier
/// release's in `EARLIER_WORLDD`: beside the rules kept that one is played, starts again and leaves them as they are.
fn goes_out_as_its_entries_say(tag: &str, facts: &str, entries: &Path, at: (i64, i64)) {
    let d = scratch(tag);
    let mut w = seed_entries(&d, facts, 2, at, Some(entries));
    let (c, god) = creator(0xca);
    static_creator(&w, c);
    // On the test clock a world's folder is one run's: each run has a copy.
    let (fresh, own) = (d.join("fresh"), w.dir.clone());
    copy(&own, &fresh);
    let program = Path::new(env!("CARGO_BIN_EXE_worldd"));
    let first = sent(program, &w, &d.join("a"), god);
    let rules = std::fs::read_to_string(w.dir.join(RULES)).unwrap();

    let mut all = Vec::new();
    for e in std::fs::read_dir(w.dir.join("entries")).unwrap().flatten() {
        let v = json::parse(&std::fs::read_to_string(e.path()).unwrap()).unwrap();
        let kind = v.get("kind").and_then(json::Value::str).unwrap().to_owned();
        all.push((kind, v));
    }
    let (world, _) = served_copy(&w);
    let plain = |k: &str| replica::world_model::plain(k).to_owned();
    let kinds: BTreeSet<String> = {
        let mut out = BTreeSet::new();
        let mut todo = vec![world.tree().root()];
        while let Some(h) = todo.pop() {
            todo.extend(world.tree().children(h).unwrap_or_default());
            out.insert(plain(world.tree().node(h).unwrap().kind().as_str()));
        }
        out
    };
    let bare = kinds
        .iter()
        .filter(|k| !all.iter().any(|(e, _)| plain(e) == **k));
    let bare: Vec<&String> = bare.collect();
    println!("{tag}: {} entries; kinds with none: {bare:?}", all.len());
    assert!(!bare.is_empty(), "a kind that has no entry");
    // In this process no other rule stands: these are the entries' alone.
    let closed = worldd::closed::Closed::of(&all);
    let hidden = closed.hidden(world.tree()).len();
    let kept = closed.kept_names();
    let keeping = kinds.iter().filter(|k| kept.contains_key(*k)).count();
    let withheld = first.soul.values().filter(|r| r.is_none()).count();
    println!(
        "{tag}: {hidden} things hidden, {keeping} kinds that keep a field, {withheld} records withheld"
    );
    assert!(first.creator.values().all(Option::is_some));
    if hidden == 0 && keeping == 0 {
        assert!(first.soul == first.creator, "a Soul is sent all of it");
    }
    assert!(first.soul.len() > 50, "{} records", first.soul.len());

    if let Some(made) = std::env::var_os("MADE_WORLDD") {
        w.dir = d.join("made").join("w");
        copy(&fresh, &w.dir);
        let by_made = sent(Path::new(&made), &w, &d.join("b"), god);
        assert!(
            !w.dir.join(RULES).exists(),
            "an earlier build keeps no rules"
        );
        assert!(by_made.creator == first.creator, "the creator's copy");
        assert!(by_made.soul == first.soul, "a Soul's copy");
        assert!(by_made.public == first.public, "the public baseline");
        println!(
            "{tag}: the build before sends the same {} records and {} bytes of baseline",
            first.soul.len(),
            first.public.len()
        );
    }
    if let Some(earlier) = std::env::var_os("EARLIER_WORLDD") {
        w.dir = d.join("earlier").join("w");
        copy(&own, &w.dir);
        for (n, soul) in w.souls.iter().enumerate() {
            let socket = d.join(format!("e{n}"));
            let s = serve_by(Path::new(&earlier), &w, &socket, None, &[], &[]);
            s.line("listening ", 300);
            let mut hand = Hand::new(&socket, &w, *soul);
            hand.walk_to(w.ground, v3((at.0 + 2 * n as i64) * M, 0, (at.1 + 1) * M));
            let got = socket_end(&mut hand.s);
            assert_eq!(
                got.kind, 1,
                "played by the earlier release, start {n}: {got:?}"
            );
        }
        assert_eq!(std::fs::read_to_string(w.dir.join(RULES)).unwrap(), rules);
        println!("{tag}: the earlier release starts twice beside the rules kept");
    }
    // The next start has the rules kept beside its entries, and an equal world sends the same.
    w.dir = d.join("again").join("w");
    copy(&fresh, &w.dir);
    std::fs::write(w.dir.join(RULES), &rules).unwrap();
    let again = sent(program, &w, &d.join("c"), god);
    assert!(again == first, "with the rules kept");
    assert_eq!(std::fs::read_to_string(w.dir.join(RULES)).unwrap(), rules);
}

#[test]
fn a_world_with_all_its_entries_goes_out_as_they_say() {
    let d = scratch("shown-all-of");
    let entries = library(&d, &["body/humanoid.json", "food/coffee_mug.json"]);
    let facts = testworld::generate(1, 40).unwrap().text;
    goes_out_as_its_entries_say("shown-all", &facts, &entries, (-40, 30));
}

/// The same of Eden, with the whole library. Needs the Eden facts file (`EDEN_FACTS`, else
/// `.local/import-eden/eden-2026.facts.json`; `v2/tools/import-eden/README.md`).
#[test]
#[ignore = "needs the generated Eden facts file (EDEN_FACTS)"]
fn eden_with_all_its_entries_goes_out_as_they_say() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = std::env::var("EDEN_FACTS")
        .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
    let facts = std::fs::read_to_string(facts).expect("the Eden facts file");
    let entries = PathBuf::from(format!("{root}/content/kinds"));
    goes_out_as_its_entries_say("shown-eden", &facts, &entries, (52, 3));
}
