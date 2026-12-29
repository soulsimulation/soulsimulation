//! Who is told a field whose kind keeps it to some (`audience` in its `state`): read on every way out of a served world.
use super::closed_links::Client;
use super::closed_public::{entries, entry_of, stream_past, watch};
use super::*;
use replica::effects::{Body, Change, Effect};

/// The count of cards of a hand (`content/kinds/games/card_hand.json`), its player's alone.
const CARDS: u64 = 28;
/// A text of the hand's that this case adds to its kind, its player's alone as the cards are: long enough to be held
/// as a record of its own (`replica::tree::FIELD_APART`).
const NOTES: u64 = 40;
/// The kept field of the kind the creator defines here, its owner's alone.
const COINS: u64 = 28;
/// A field of that kind that is everyone's.
const BEADS: u64 = 29;

/// The values an entry writes to `field` of `node`.
fn writes(e: &Effect, node: Id, field: u64) -> Vec<Value> {
    let Body::Changes(cs) = &e.body else {
        return Vec::new();
    };
    let value = |c: &replica::effects::ChangeRec| match &c.change {
        Change::Set {
            node: n,
            field: f,
            to,
            ..
        } if *n == node && *f == field => Some(to.clone()),
        Change::Create {
            node: n, fields, ..
        } if *n == node => fields.get(&field).cloned(),
        _ => None,
    };
    cs.iter().filter_map(value).collect()
}

/// What `actor`'s copy holds in `field` of `node`, synced afresh past the log's newest entry: none when its record of
/// the node has no such field, or it has no record of it.
pub(super) fn held(w: &Seeded, socket: &Path, actor: Actor, node: Id, field: u64) -> Option<Value> {
    record_of(w, socket, actor, node)?.get(&field).cloned()
}

/// The fields of `actor`'s records of `node`, synced afresh past the log's newest entry: those of its own record and
/// each one held as a record of its own; under 0, the numbers of the fields its record names by hash. None when the
/// copy has no record of it.
pub(super) fn record_of(
    w: &Seeded,
    socket: &Path,
    actor: Actor,
    node: Id,
) -> Option<BTreeMap<u64, Value>> {
    let newest = logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .last()
        .unwrap()
        .envelope
        .sequence;
    let mut c = Client::new(socket, actor);
    let end = Instant::now() + Duration::from_secs(60);
    while c.sync() <= newest {
        assert!(Instant::now() < end, "the copy follows the log");
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut fields = None;
    for r in c.records().values().flatten() {
        let Ok(Value::Map(m)) = decode(r).map(|d| d.value) else {
            continue;
        };
        if m.get(&1).and_then(|id| replica::effects::read_id(id).ok()) != Some(node) {
            continue;
        }
        let all: &mut BTreeMap<u64, Value> = fields.get_or_insert_with(BTreeMap::new);
        if let Some(Value::Map(f)) = m.get(&6) {
            all.extend(f.clone());
        }
        if let Some(Value::Array(apart)) = m.get(&0) {
            let named = apart.iter().filter_map(|pair| match pair {
                Value::Array(p) => p.first().cloned(),
                _ => None,
            });
            all.insert(0, Value::Array(named.collect()));
        }
    }
    fields
}

/// Whether `actor`'s record of `node` names `field` as one held apart, by its hash ([`record_of`]'s 0).
fn names_apart(w: &Seeded, socket: &Path, actor: Actor, node: Id, field: u64) -> bool {
    let fields = record_of(w, socket, actor, node).unwrap_or_default();
    matches!(fields.get(&0), Some(Value::Array(named)) if named.contains(&Value::Uint(field)))
}

/// A hand's cards are its player's: the player's copy and the creator's hold the count, another Soul's does not, and
/// the public stream never carries it, whether a form wrote it, a creator's edit or its undo. One who lays the hand
/// down is told no more, and one who takes it up is. The same for a kind the creator defines while the world runs.
/// The log keeps every value. With `closed`, the world also has a closed container's kind; without, it has none.
async fn told_to_its_player_alone(name: &str, closed: bool) {
    let d = scratch(name);
    let facts = testworld::generate(1, 0).unwrap().text;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let shipped = match closed {
        true => entries(&d),
        false => {
            let out = d.join("entries");
            std::fs::create_dir_all(&out).unwrap();
            std::fs::copy(root.join("body/humanoid.json"), out.join("humanoid.json")).unwrap();
            out
        }
    };
    for file in ["card_table.json", "card_hand.json", "table_hand.json"] {
        std::fs::copy(root.join("games").join(file), shipped.join(file)).unwrap();
    }
    // The hand with a text beside its cards, told as they are.
    let hand_entry = std::fs::read_to_string(shipped.join("card_hand.json")).unwrap();
    let with_notes = hand_entry.replacen(
        "\"cards\": {",
        "\"notes\": {\"n\": 40, \"type\": \"text\", \"default\": null, \"audience\": {\"rule\": \"linked\", \"link\": \"player\"}},\n    \"cards\": {",
        1,
    );
    assert_ne!(with_notes, hand_entry, "the hand has a text");
    std::fs::write(shipped.join("card_hand.json"), with_notes).unwrap();
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&shipped));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc7);
    record(&bucket, &w, c);
    let socket = d.join("s");
    // The public stream's generations begin by the rule for kept fields here (`KEEPS_NEW`).
    let s = serve_env(&w, &socket, Some(&bucket), &[("SOULS_STREAM_KEEPS", "1")]);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let at = |name: u64, kind: Name, parent: Id, x: i64, z: i64| Op::Place {
        name,
        kind,
        parent: Ref::Node(parent),
        at: Spot {
            slot: None,
            position: v3(x, 0, z),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let ops = vec![
        at(1, pinned("eden:card_table"), w.ground, -30 * M, 26 * M),
        at(2, pinned("eden:card_hand"), w.ground, -30 * M, 27_600_000),
    ];
    let (got, _) = send(&mut ws, edit_batch_intent(&w, god, 1, 0, ops)).await;
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let (table, hand) = (got.names[&1], got.names[&2]);
    let mut version = got.version;
    let [mut player, mut other] = [0, 1].map(|n| Hand::new(&socket, &w, w.souls[n]));
    for (h, x) in [(&mut player, -30_300_000), (&mut other, -29_200_000)] {
        h.walk_to(w.ground, v3(x, 0, 28_000_000));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    // The other Soul follows its own body from here on: until it takes the hand up it is sent none of its cards.
    let seen = watch(&socket, w.souls[1], body_of(&w, w.souls[1]));
    let soul = |n: usize| Actor::Soul(w.souls[n]);
    let cards = |actor: Actor| held(&w, &socket, actor, hand, CARDS);
    let pack = || {
        BTreeMap::from([(
            1,
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(b"pack".to_vec()),
                table.to_value(),
            ])]),
        )])
    };
    // A form's write.
    let got = player.act("eden:take_up", hand, BTreeMap::new());
    eprintln!("takes the hand up: {got:?}");
    let got = player.act("eden:draw", hand, pack());
    eprintln!("draws: {got:?}");
    let one = Some(Value::Uint(1));
    assert_eq!(cards(soul(0)), one, "the player's copy, a card drawn");
    assert_eq!(cards(god), one, "the creator's copy, a card drawn");
    assert_eq!(cards(soul(1)), None, "another Soul's copy, a card drawn");
    // A creator's plain edit, and its undo.
    let edits = [
        (
            Asked::Batch(
                vec![Op::Set {
                    node: Ref::Node(hand),
                    field: CARDS,
                    to: Value::Uint(7),
                }],
                None,
            ),
            Some(Value::Uint(7)),
        ),
        (Asked::Undo, one.clone()),
    ];
    for (n, (asked, now)) in (2..).zip(edits) {
        let mut got = send(&mut ws, asked_intent(&w, god, n * 10, version, &asked))
            .await
            .0;
        if got.reason == "edit.stale" {
            let again = asked_intent(&w, god, n * 10 + 1, got.version, &asked);
            got = send(&mut ws, again).await.0;
        }
        assert_eq!(got.kind, 1, "the edit: {got:?}");
        version = got.version;
        assert_eq!(cards(soul(0)), now, "the player's copy, edit {n}");
        assert_eq!(cards(god), now, "the creator's copy, edit {n}");
        assert_eq!(cards(soul(1)), None, "another Soul's copy, edit {n}");
    }
    // A field large enough to be held as a record of its own: the node's record names it by hash for those it is told
    // to, and for nobody else, and the record itself goes the same way.
    let long = Value::Bytes(vec![b'n'; 2400]);
    let notes = |actor: Actor| {
        let value = held(&w, &socket, actor, hand, NOTES);
        (names_apart(&w, &socket, actor, hand, NOTES), value)
    };
    let (given, kept) = ((true, Some(long.clone())), (false, None));
    let asked = Asked::Batch(
        vec![Op::Set {
            node: Ref::Node(hand),
            field: NOTES,
            to: long.clone(),
        }],
        None,
    );
    let mut got = send(&mut ws, asked_intent(&w, god, 40, version, &asked))
        .await
        .0;
    if got.reason == "edit.stale" {
        got = send(&mut ws, asked_intent(&w, god, 41, got.version, &asked))
            .await
            .0;
    }
    assert_eq!(got.kind, 1, "the long text: {got:?}");
    version = got.version;
    assert_eq!(
        notes(soul(0)),
        given,
        "the player's copy, a field held apart"
    );
    assert_eq!(notes(god), given, "the creator's copy, a field held apart");
    assert_eq!(
        notes(soul(1)),
        kept,
        "another Soul's copy, a field held apart"
    );
    // The link ends, and another begins.
    let got = player.act("eden:lay_down", hand, BTreeMap::new());
    eprintln!("lays the hand down: {got:?}");
    assert_eq!(
        notes(soul(0)),
        kept,
        "who laid it down: neither the value nor its hash"
    );
    assert_eq!(cards(soul(0)), None, "who laid it down is told no more");
    assert_eq!(cards(soul(1)), None, "nor is another, yet");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let sent_before = seen.lock().unwrap().len();
    let got = other.act("eden:take_up", hand, BTreeMap::new());
    eprintln!("another takes the hand up: {got:?}");
    assert_eq!(cards(soul(1)), one, "who took it up is told");
    assert_eq!(notes(soul(1)), given, "who took it up, a field held apart");
    assert_eq!(notes(soul(0)), kept, "who laid it down, a field held apart");
    assert_eq!(cards(soul(0)), None, "who laid it down is not");
    // A kind the creator defines in the running world, with a field its owner alone is told.
    let purse = r#"{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{"coins":{"n":28,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{"rule":"owner"}},"beads":{"n":29,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{"rule":"everyone"}}},"geometry":{"bounds_mm":[200,200,200]},"text":{"name":"purse"}}"#;
    let defined = replica::kinds::defined::read(purse.as_bytes(), &|_| false).unwrap();
    let mut define = at(
        1,
        Name::new(&replica::kinds::defined::kind().0).unwrap(),
        w.root,
        0,
        0,
    );
    if let Op::Place {
        at: spot, fields, ..
    } = &mut define
    {
        spot.position = Vec3::ZERO;
        spot.support = Support::None;
        fields.insert(
            replica::kinds::defined::ENTRY,
            Value::Bytes(purse.as_bytes().to_vec()),
        );
    }
    let mut made = None;
    let asks = [
        vec![define],
        vec![at(
            1,
            Name::new(&defined.full).unwrap(),
            w.ground,
            -31 * M,
            26 * M,
        )],
        Vec::new(),
    ];
    for (n, mut ops) in (5..).zip(asks) {
        if let (true, Some(node)) = (ops.is_empty(), made) {
            ops.push(Op::Set {
                node: Ref::Node(node),
                field: COINS,
                to: Value::Uint(5),
            });
            ops.push(Op::Set {
                node: Ref::Node(node),
                field: BEADS,
                to: Value::Uint(3),
            });
        }
        let asked = Asked::Batch(ops, None);
        let mut got = send(&mut ws, asked_intent(&w, god, n * 10, version, &asked))
            .await
            .0;
        if got.reason == "edit.stale" {
            let again = asked_intent(&w, god, n * 10 + 1, got.version, &asked);
            got = send(&mut ws, again).await.0;
        }
        assert_eq!(got.kind, 1, "the creator's kind, ask {n}: {got:?}");
        version = got.version;
        if n == 6 {
            made = got.names.get(&1).copied();
        }
    }
    let purse = made.expect("the purse placed");
    let coins = |actor: Actor| held(&w, &socket, actor, purse, COINS);
    assert_eq!(coins(god), Some(Value::Uint(5)), "the creator's copy");
    assert_eq!(coins(soul(0)), None, "a Soul's copy of a creator's kind");
    assert_eq!(
        held(&w, &socket, soul(0), purse, BEADS),
        Some(Value::Uint(3)),
        "a field of a creator's kind that is everyone's is told"
    );
    // The log keeps every value, written for everyone as before.
    let log = logged(&w);
    let all = || log.iter().flat_map(|p| &p.effects);
    let logged_cards: Vec<Value> = all().flat_map(|e| writes(e, hand, CARDS)).collect();
    assert_eq!(
        logged_cards,
        [1u64, 7, 1].map(Value::Uint),
        "the log's own entries are as they were"
    );
    assert_eq!(
        all().flat_map(|e| writes(e, purse, COINS)).count(),
        1,
        "the log holds the creator's kind's field"
    );
    let last = all().last().unwrap().envelope.at;
    // A Soul standing by is sent no card of a hand it does not hold, and never the creator's kind's field.
    tokio::time::sleep(Duration::from_secs(3)).await;
    for (n, (_, b)) in seen.lock().unwrap().iter().enumerate() {
        let Some(e) = entry_of(&decode(b).unwrap().value) else {
            continue;
        };
        let mut told = writes(&e, purse, COINS);
        if n < sent_before {
            told.extend(writes(&e, hand, CARDS));
            told.extend(writes(&e, hand, NOTES));
        }
        assert!(told.is_empty(), "a Soul standing by is sent {told:?}");
    }
    // The public stream, read by nobody: its entries carry neither, and it reaches past the last of them, so its
    // state, which it checks against its entries at every cut, holds neither.
    let (dir, pointer, raw) = stream_past(&w, last);
    let Value::Map(fields) = decode(&raw).unwrap().value else {
        panic!("a pointer")
    };
    let Some(Value::Bytes(generation)) = fields.get(&8) else {
        panic!("a generation")
    };
    let parts = dir.join("g").join(replica::encode::to_hex(generation));
    let mut entries_read = 0;
    for n in 0..=pointer.newest.unwrap() {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        let p = replica::stream::StreamPart::read(&bytes).unwrap();
        for e in replica::effects::Part::read(&p.part).unwrap().effects {
            entries_read += 1;
            let told = [
                writes(&e, hand, CARDS),
                writes(&e, hand, NOTES),
                writes(&e, purse, COINS),
            ]
            .concat();
            assert!(
                told.is_empty(),
                "the public stream carries {told:?} in {:?}",
                e.events
            );
        }
    }
    assert!(entries_read > 0, "the public stream has entries");
    drop(s);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hands_cards_are_told_to_its_player_alone() {
    told_to_its_player_alone("field-audience", true).await;
}

/// The same in a world none of whose kinds is a closed container.
#[tokio::test(flavor = "multi_thread")]
async fn a_hands_cards_are_told_to_its_player_alone_with_no_closed_kind() {
    told_to_its_player_alone("field-audience-open", false).await;
}
