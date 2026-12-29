//! #8861, served: what the public is told of the things in a closed container. A stump that closes, seen into by its
//! keeper alone, holds a mug its creator put in it; the creator makes a Soul its keeper, and that Soul takes a second mug
//! from the ground, hides it in the stump, finds it again and sets it down. The creator also links the stump to the
//! first mug. Read back are the saved public bundles, the public stream and what
//! the view tier sends a second Soul who stands by: none names the first mug at all, nor the second while it is in the
//! stump. The view tier sends a Soul the entries about the bodies near it (`views::interest`), never a thing's own: its
//! half here shows only that no such entry names a mug. Both Souls' views are told on past the find.
use super::*;
use replica::effects::{Body, Effect, Header, TransferRec};
use replica::history::{Bundle, DayIndex, seek};
use replica::stream::{Pointer, StreamPart, public::PublicPlayer};

/// The shipped stump with room for two, and the shipped mug.
pub(super) fn entries(d: &Path) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let out = d.join("entries");
    std::fs::create_dir_all(&out).unwrap();
    let stump = std::fs::read_to_string(root.join("containers/hollow_stump.json")).unwrap();
    // Seen into by the Souls its keeper links name (the hider here), so that the hider may find what it hid.
    let two = stump
        .replace(
            "\"most\": 1,",
            "\"most\": 2, \"places_mm\": [[-60, 930, 40], [60, 930, 40]],",
        )
        .replace(
            "\"rule\": \"creator\"",
            "\"rule\": \"linked\", \"link\": \"keeper\"",
        );
    assert_eq!(
        two.matches("keeper").count(),
        1,
        "the stump is kept by a link"
    );
    assert_ne!(two, stump, "the stump's one place is made two");
    std::fs::write(out.join("hollow_stump.json"), two).unwrap();
    for (folder, file) in [("food", "coffee_mug.json"), ("body", "humanoid.json")] {
        std::fs::copy(root.join(folder).join(file), out.join(file)).unwrap();
    }
    out
}

/// `v` as a log entry; none when it is another sort of record (a subtree carried in).
pub(super) fn entry_of(v: &Value) -> Option<Effect> {
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes([&[0x12, 0x20][..], &[0; 32]].concat())),
        (2, Value::Array(vec![v.clone()])),
    ]));
    let part = replica::effects::Part::read(&encode(&part).unwrap()).ok()?;
    part.effects.into_iter().next()
}

pub(super) fn has(bytes: &[u8], id: Id) -> bool {
    let id = encode(&id.to_value()).unwrap();
    bytes.windows(id.len()).any(|w| w == id)
}

/// What one place told of the world: its entries, and whether the public's copy it gives holds a node at a time.
/// A part of the public stream: from, to, and whether the public's world holds a thing after it.
type Span = (i64, i64, bool);

/// What a view was sent: each entry's world time and bytes, as they come.
pub(super) type Seen = Arc<std::sync::Mutex<Vec<(i64, Vec<u8>)>>>;

pub(super) struct Told {
    pub(super) place: &'static str,
    pub(super) entries: Vec<(i64, Vec<u8>)>,
}

impl Told {
    /// Each entry that names `id` from `from` until `to`, as the words of its events and its node.
    pub(super) fn naming(&self, id: Id, from: i64, to: i64) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(at, b)| (from..to).contains(at) && has(b, id))
            .map(|(at, b)| {
                let e = entry_of(&decode(b).unwrap().value).map_or_else(
                    || String::from("a subtree carried in"),
                    |e| {
                        let said: Vec<&str> =
                            e.events.iter().flatten().map(|v| v.name.as_str()).collect();
                        format!("{said:?} at {:?}", e.envelope.node)
                    },
                );
                format!("{}: {e}, {} us in", self.place, at - from)
            })
            .collect()
    }
}

/// Follows `soul`'s body on the view tier's socket, at `full`, as the gateway subscribes a Soul: every entry it is sent.
pub(super) fn watch(socket: &Path, soul: Id, body: Id) -> Seen {
    let mut s = connect_socket(&socket.with_extension("views"));
    let follow = Value::Map([(2, body.to_value())].into());
    let request = BTreeMap::from([
        (1, Value::Array(vec![follow])),
        (2, Value::Uint(replica::views::Level::Full.number())),
        (3, Value::Uint(1_000_000)),
    ]);
    let f = encode(&Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (2, Value::Map(request)),
        (3, Value::Array(vec![soul.to_value(), body.to_value()])),
    ])))
    .unwrap();
    s.write_all(&u32::try_from(f.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&f).unwrap();
    let got = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (out, (held, first)) = (Arc::clone(&got), channel());
    std::thread::spawn(move || {
        let mut len = [0u8; 4];
        while s.read_exact(&mut len).is_ok() {
            let mut f = vec![0u8; u32::from_be_bytes(len) as usize];
            if s.read_exact(&mut f).is_err() {
                return;
            }
            let Value::Map(m) = decode(&f).unwrap().value else {
                panic!("a view frame")
            };
            assert!(!m.contains_key(&3), "subscribed: {m:?}");
            let _ = held.send(());
            let Some(Value::Bytes(item)) = m.get(&2) else {
                continue;
            };
            let Value::Map(item) = decode(item).unwrap().value else {
                continue;
            };
            let entry = match (item.get(&1), item.get(&2)) {
                (Some(Value::Uint(1)), Some(v)) => v.clone(),
                (Some(Value::Uint(9)), Some(Value::Bytes(b))) => decode(b).unwrap().value,
                _ => continue,
            };
            if let Some(e) = entry_of(&entry) {
                let b = encode(&entry).unwrap();
                out.lock().unwrap().push((e.envelope.at, b));
            }
        }
    });
    first
        .recv_timeout(Duration::from_secs(60))
        .expect("the view is held");
    got
}

/// The public stream's folder, and its pointer once it shows the world past `t`: a part ends after `t`, or nothing
/// happens until after it. Refused after 60 s, saying how far behind the pointer stands; the served world has said
/// what holds it back (`worldd: the public stream is held back: ...`, #9104), shown with the test's output. A fresh world
/// listens before its stream's first flush, which writes `views/world.json` (#8398): that is waited for too, not read
/// once.
pub(super) fn stream_past(w: &Seeded, t: i64) -> (PathBuf, Pointer, Vec<u8>) {
    let end = Instant::now() + Duration::from_secs(60);
    let named = w.dir.join("views/world.json");
    let world = loop {
        if let Ok(text) = std::fs::read_to_string(&named) {
            break json::parse(&text).unwrap();
        }
        assert!(
            Instant::now() < end,
            "the public stream's first flush: no views/world.json"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let dir = w
        .dir
        .join(world.get("stream").and_then(json::Value::str).unwrap());
    loop {
        let raw = std::fs::read(dir.join("pointer")).unwrap_or_default();
        let read = Pointer::read(&raw);
        if let Ok(p) = &read
            && p.newest_to.max(p.quiet_until).is_some_and(|to| to > t)
        {
            return (dir, read.unwrap(), raw);
        }
        if Instant::now() >= end {
            // How far its parts and its still time reach, from `t`, and how long ago (ms of the machine's clock) it
            // was written.
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            let behind = read.as_ref().map(|p| {
                (
                    p.newest_to.map(|n| n - t),
                    p.quiet_until.map(|q| q - t),
                    ms - p.anchor_wall_ms as i64,
                )
            });
            panic!(
                "the public stream reaches {t}: (newest_to - t, quiet_until - t, ms since written) = {behind:?}"
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The public stream's reader at its baseline, the folder of its parts and how many there are, once it shows the world
/// past `t`.
pub(super) fn reader(w: &Seeded, t: i64) -> (PublicPlayer, PathBuf, u64) {
    let (dir, pointer, raw) = stream_past(w, t);
    let Value::Map(fields) = decode(&raw).unwrap().value else {
        panic!("a pointer")
    };
    let Some(Value::Bytes(generation)) = fields.get(&8) else {
        panic!("a generation")
    };
    let headers = dir.ancestors().nth(3).unwrap().join("headers");
    let header = std::fs::read(headers.join(replica::encode::to_hex(&pointer.header))).unwrap();
    let parts = dir.join("g").join(replica::encode::to_hex(generation));
    let baseline = std::fs::read(parts.join("baseline")).unwrap();
    let player = PublicPlayer::start(&header, &baseline).unwrap();
    (player, parts, pointer.newest.map_or(0, |n| n + 1))
}

/// The public stream as its reader plays it, once it shows the world to `t`: its entries, whether the public state
/// holds `id` after each part that ends by each of `times`, and each part's span with whether it holds `id` after it.
fn stream(w: &Seeded, t: i64, id: Id, times: &[i64]) -> (Told, Vec<bool>, Vec<Span>) {
    let (mut player, parts, count) = reader(w, t);
    let (mut entries, mut held, mut spans) = (Vec::new(), vec![false; times.len()], Vec::new());
    for n in 0..count {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        let p = StreamPart::read(&bytes).unwrap();
        player.play(&bytes).expect("the public reader plays it");
        let part = replica::effects::Part::read(&p.part).unwrap();
        entries.extend(
            part.effects
                .iter()
                .map(|e| (e.envelope.at, encode(&e.to_value()).unwrap())),
        );
        let Value::Map(state) = player.state() else {
            panic!("a public state")
        };
        let holds = has(&encode(&state[&2]).unwrap(), id);
        spans.push((p.from, p.to, holds));
        for (i, at) in times.iter().enumerate() {
            if p.to <= *at {
                held[i] = holds;
            }
        }
    }
    let place = "the public stream";
    (Told { place, entries }, held, spans)
}

/// The public stream's entries, once it shows the world past `t`: each its world time and its bytes.
pub(super) fn streamed(w: &Seeded, t: i64) -> Vec<(i64, Vec<u8>)> {
    stream(w, t, w.ground, &[]).0.entries
}

/// The saved bundles in the world's public history, once they hold an entry at `t`: their entries, every bundle's bytes
/// and whether the world a bundle gives back holds `id` at each of `times`.
pub(super) fn bundles(
    w: &Seeded,
    t: i64,
    id: Id,
    times: &[i64],
) -> (Told, Vec<Vec<u8>>, Vec<bool>) {
    let header = Header::read(&std::fs::read(w.dir.join("header")).unwrap()).unwrap();
    let history = w.dir.join("history");
    let read = |key: &str| -> Bundle {
        let stored = std::fs::read(history.join(key)).expect("a bundle its index names");
        Bundle::read(&archive::bundle_body(&stored).unwrap()).unwrap()
    };
    let records = |b: &Bundle| -> Vec<(i64, Vec<u8>)> {
        let Value::Map(view) = &b.view else {
            panic!("a view")
        };
        let Some(Value::Array(records)) = view.get(&8) else {
            panic!("its records")
        };
        let mut at = b.start;
        let mut out: Vec<(i64, Vec<u8>)> = Vec::new();
        for r in records.iter().rev() {
            if let Some(e) = entry_of(r) {
                at = e.envelope.at;
            }
            // A subtree carried in stands before the arrival it lands with.
            out.push((at, encode(r).unwrap()));
        }
        out.reverse();
        out
    };
    let end = Instant::now() + Duration::from_secs(90);
    let found = loop {
        let mut all = Vec::new();
        for day in std::fs::read_dir(history.join("bundles"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Ok(bytes) = std::fs::read(day.path().join("index")) {
                all.extend(DayIndex::read(&bytes).unwrap().bundles);
            }
        }
        all.sort();
        let all: Vec<Bundle> = all.iter().map(|(_, key, _)| read(key)).collect();
        if all.iter().flat_map(records).any(|(at, _)| at >= t) {
            break all;
        }
        assert!(Instant::now() < end, "the saved bundles reach {t}");
        std::thread::sleep(Duration::from_millis(250));
    };
    let held = times
        .iter()
        .map(|at| {
            let b = found.iter().rev().find(|b| b.start <= *at).expect("one");
            let s = seek::state_at(b, &header, *at).expect("the moment is made again");
            s.nodes.contains_key(&id)
        })
        .collect();
    let told = Told {
        place: "a saved bundle",
        entries: found.iter().flat_map(records).collect(),
    };
    (
        told,
        found.iter().map(|b| b.bytes().to_vec()).collect(),
        held,
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn i8861_what_is_in_a_closed_container_is_told_to_nobody_who_could_not_see_it() {
    let d = scratch("i8861");
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&entries(&d)));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc8);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (stump, mug) = (pinned("eden:hollow_stump"), pinned("eden:coffee_mug"));
    let inside = *rules.kinds[stump.as_str()].slots.keys().next().unwrap();
    let place = |kind: &Name, parent: Id, slot: Option<u64>, x: i64| Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(parent),
        at: Spot {
            slot,
            position: slot.map_or(Vec3::new(x, 0, 30 * M), |_| Vec3::ZERO),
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
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let mut placed = Vec::new();
    let mut version = 0;
    for (what, slot, x) in [
        (&stump, None, -34 * M),
        (&mug, Some(inside), 0),
        (&mug, None, -36 * M),
    ] {
        let parent = slot.map_or(w.ground, |_| placed[0]);
        let op = place(what, parent, slot, x);
        let sequence = placed.len() as u64 + 1;
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, version, op)).await;
        assert_eq!(got.kind, 1, "{what:?} placed: {got:?}");
        version = got.version;
        placed.push(got.names[&1]);
    }
    let (stump, first, second) = (placed[0], placed[1], placed[2]);

    let (mut hider, mut by) = (
        Hand::new(&socket, &w, w.souls[0]),
        Hand::new(&socket, &w, w.souls[1]),
    );
    for (hand, x, z) in [(&mut hider, -37 * M, 30 * M), (&mut by, -36 * M, 33 * M)] {
        hand.walk_to(w.ground, v3(x, 0, z));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "the Soul is born and walks: {got:?}");
    }
    let its = watch(&socket, w.souls[0], body_of(&w, w.souls[0]));
    let anothers = watch(&socket, w.souls[1], body_of(&w, w.souls[1]));
    // The creator makes the hider the stump's keeper, who sees into it and the one standing by does not, and links the
    // stump to the first mug in it: an entry at the stump that names only the mug inside.
    let link = |name, ty: &str, to: Id| Op::Link {
        name,
        ty: Name::new(ty).unwrap(),
        ends: [Ref::Node(stump), Ref::Node(to)],
        owner: replica::world_model::End::First,
        field: 0,
        row: Vec::new(),
        door: None,
        bare: true,
    };
    // A body's own moves make an edit at it stale: each is planned on the world as it is now, and asked again then.
    let mut sequence = 3;
    for (op, what) in [
        (
            link(1, "eden:keeper", body_of(&w, w.souls[0])),
            "the keeper",
        ),
        (link(2, "eden:tag", first), "the link to the first mug"),
    ] {
        let got = loop {
            sequence += 1;
            let planned = served_copy(&w).0.version().max(version);
            let intent = edit_intent(&w, god, sequence, planned, op.clone());
            let (got, _) = send(&mut ws, intent).await;
            version = version.max(got.version);
            if got.reason != "edit.stale" || sequence > 20 {
                break got;
            }
        };
        assert_eq!(got.kind, 1, "{what} made: {got:?}");
    }
    let thing = |t: Id| {
        BTreeMap::from([(
            1,
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(b"thing".to_vec()),
                t.to_value(),
            ])]),
        )])
    };
    for (verb, at, parameters) in [
        ("eden:take", second, BTreeMap::new()),
        ("eden:hide", stump, thing(second)),
        ("eden:search", stump, thing(second)),
        ("hands:set-down", second, BTreeMap::new()),
    ] {
        let got = hider.act(verb, at, parameters);
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
        // The stream has a part end between one act and the next, so that its world is read between them.
        let newest = logged(&w)
            .iter()
            .flat_map(|p| &p.effects)
            .last()
            .unwrap()
            .envelope
            .at;
        stream_past(&w, newest);
    }

    // When the second mug changed holder, as the log has it: into the hand, the stump, the hand and the open.
    let moves: Vec<(i64, Id)> = logged(&w)
        .iter()
        .flat_map(|p| &p.effects)
        .filter_map(|e| match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) if *node == second => {
                Some((e.envelope.at, pose.frame.node))
            }
            _ => None,
        })
        .collect();
    let body = body_of(&w, w.souls[0]);
    let to: Vec<Id> = moves.iter().map(|m| m.1).collect();
    assert_eq!(to[..3], [body, stump, body], "in and out: {moves:?}");
    let (hid, found, last) = (moves[1].0, moves[2].0, moves[3].0);
    let times = [hid - 1, found - 1, last];
    let (from, ever) = (i64::MIN / 2, i64::MAX / 2);

    let (streamed, stream_holds, spans) = stream(&w, last, second, &times);
    let (saved, saved_bytes, saved_holds) = bundles(&w, last, second, &times);
    let of = |got: &Seen| got.lock().unwrap().clone();
    let end = Instant::now() + Duration::from_secs(30);
    while !of(&anothers)
        .iter()
        .any(|(at, b)| *at >= found && has(b, body))
    {
        assert!(Instant::now() < end, "the one who stands by is told on");
        std::thread::sleep(Duration::from_millis(50));
    }
    while !of(&its).iter().any(|(at, b)| *at >= found && has(b, body)) {
        assert!(Instant::now() < end, "the one who hid it is told on");
        std::thread::sleep(Duration::from_millis(50));
    }
    let view = Told {
        place: "another Soul's view",
        entries: of(&anothers),
    };

    let mut tells = Vec::new();
    for told in [&saved, &streamed, &view] {
        println!("{}: {} entries", told.place, told.entries.len());
        for (what, id, from, to) in [
            ("the first mug", first, from, ever),
            ("the second mug, hidden", second, hid + 1, found),
        ] {
            let named = told.naming(id, from, to);
            tells.extend(named.into_iter().map(|n| format!("{what}, {n}")));
        }
        // Where the second went is not said either: no entry at its hiding names it beside the stump.
        for (_, b) in told.entries.iter().filter(|(at, _)| *at == hid) {
            if has(b, second) && has(b, stump) {
                tells.push(format!("the second mug put in the stump, {}", told.place));
            }
        }
    }
    let named = saved_bytes.iter().filter(|b| has(b, first)).count();
    if named > 0 {
        tells.push(format!("the first mug's id is in {named} saved bundles"));
    }
    for (place, holds) in [(saved.place, saved_holds), (streamed.place, stream_holds)] {
        if holds != [true, false, true] {
            tells.push(format!(
                "{place}: the second mug is in the public's world before it is hidden, while it is, and once it is \
                 set down again: {holds:?}"
            ));
        }
    }
    assert!(
        tells.is_empty(),
        "told in public:\n{}\nthe mug hidden at {hid}, found at {found}, set down at {last}; the stream's parts \
         (from, to, whether it holds the mug after): {spans:?}",
        tells.join("\n")
    );
}
