//! #11564: what stands of a creator's own thing follows its state, in a served world: a drawbridge over a ditch, a cage
//! with a door that is no doorway, a wall that slides in.
use super::named_things::{At, room_of};
use super::*;
use replica::kinds::defined;
use replica::kinds::follows::{F_LEVEL, F_SURFACES};
use replica::kinds::solid::F_SOLIDS;
use replica::tree::F_SCALE;
use replica::world_model::show;
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, F_OUTLINE};

/// A cage of 4 m a side, open to +z until it is on; its bounds hold what is up to 2 m before it.
const CAGE: &str = r#"{"bounds_mm":[4000,2400,8000],"solids_mm":[[-1950,0,50,2000,0,0,2400],[1950,0,50,2000,0,0,2400],[0,-1950,2000,50,0,0,2400]],"while":[{"field":"on","is":["true"],"solids_mm":[[0,1950,2000,50,0,0,2400]]}]}"#;

/// A castle of 16 m a side, its gate to +z shut while it is on.
const CASTLE: &str = r#"{"bounds_mm":[16000,2400,16000],"solids_mm":[[-7950,0,50,8000,0,0,2400],[7950,0,50,8000,0,0,2400],[0,-7950,8000,50,0,0,2400]],"while":[{"field":"on","is":["true"],"solids_mm":[[0,7950,8000,50,0,0,2400]]}]}"#;

/// The state every one of them has.
const STATE: u64 = 28;

/// Flat ground of 128 m a side, with a ditch 4 m wide and 3 m deep right across it, from z = 4 m to 8 m.
fn ditched() -> String {
    let classes = b64(&[0; 256]);
    let tile = |tx: i32, tz: i32| {
        let mut heights = Vec::new();
        for j in 0..=16 {
            for _ in 0..=16 {
                let deep: i32 = if (4..=8).contains(&(tz * 16 + j)) {
                    -3_000
                } else {
                    0
                };
                heights.extend_from_slice(&deep.to_le_bytes());
            }
        }
        let heights = b64(&heights);
        format!(r#"{{"tx":{tx},"tz":{tz},"heights":"{heights}","classes":"{classes}"}}"#)
    };
    let tiles: Vec<String> = (-4..4)
        .flat_map(|z| (-4..4).map(move |x| tile(x, z)))
        .collect();
    let hash = "c1".repeat(32);
    format!(
        r#"{{"format":"souls/import-eden/1",
        "kinds":[{{"ref":"core-chair@1","hash":"{hash}","name":"eden:chair","form":"point"}}],
        "things":[{{"id":"chair","def":"core-chair@1","ref":"core-chair@1","parent":null,
            "pose":[-40000,0,-40000,0],"world":[-40000,0,-40000,0],"scale_ppm":1000000,"name":"chair",
            "entry":"eden:chair","solids":[[0,0,220,209,0,0,500]]}}],
        "doors":[],"places":[],"bake":{{}},"byRef":{{}},"ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        tiles.join(",")
    )
}

/// A thing whose state `on` its forms `turn_on` and `turn_off` set, and `visit` for 3 s, from anywhere; or at its `lever`, a
/// point of it, all of them (`true`) or `turn_off` alone. `turn_off` needs what `needs` says.
fn record(kind: &str, geometry: &str, lever: Option<([i64; 3], bool)>, needs: &str) -> String {
    let all = lever.is_some_and(|(_, all)| all);
    let (points, steps) = match lever {
        Some(([x, y, z], _)) => (
            format!(r#""lever":{{"role":"contact","at_mm":[{x},{y},{z}]}}"#),
            r#"{"step":"move","move":"press","at":"lever"}"#,
        ),
        None => (String::new(), ""),
    };
    let set = |to: bool, who: &str, starts: &str, more: &str| {
        let there = starts == "act" && (all || !to);
        let steps = if there { steps } else { "" };
        let needs = if more.is_empty() && !to { needs } else { "" };
        format!(
            r#"{{"who":"{who}","starts":"{starts}","needs":[{needs}],"steps":[{steps}],"effects":[{{"change":"set","field":"on","to":{to},"event":"turned"}}{more}]}}"#
        )
    };
    let timer = r#",{"change":"timer","form":"by_itself","after_us":3000000}"#;
    format!(
        r#"{{"format":"souls-entry/1","kind":"mine:{kind}","owner":"thing","state":{{"on":{{"n":{STATE},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"points":{{{points}}},"geometry":{geometry},"forms":{{"turn_on":{},"turn_off":{},"visit":{},"by_itself":{}}}}}"#,
        set(true, "anyone", "act", ""),
        set(false, "anyone", "act", ""),
        set(true, "anyone", "act", timer),
        set(false, "world", "timer", " ")
    )
}

const POSTS: &str = "[-1400,3000,100,100,0,0,3000],[1400,3000,100,100,0,0,3000]";
const UP: &str = "[0,3000,1300,60,0,0,3000]";

/// A drawbridge: down while it is on, else its deck stands up across the way, its lever on the near bank. A [`CAGE`] with
/// its lever outside. A wall
/// as big as the whole thing, there while it is on. A flat cover over the place it is put at, there until it is on.
fn records() -> [String; 4] {
    let bridge = format!(
        r#"{{"bounds_mm":[3000,3000,18000],"solids_mm":[{POSTS}],"while":[{{"field":"on","is":["false"],"solids_mm":[{UP}]}},{{"field":"on","is":["true"],"floors":[{{"top_mm":100,"size_mm":[2400,6000],"at_mm":[0,6000]}}]}}]}}"#
    );
    let wall = r#"{"bounds_mm":[2000,2000,400],"solids_mm":[],"while":[{"field":"on","is":["true"],"solids_mm":[[0,0,1000,200,0,0,2000]]}]}"#;
    let cover = r#"{"bounds_mm":[2000,20,2000],"solids_mm":[],"while":[{"field":"on","is":["false"],"solids_mm":[[0,0,1000,1000,0,0,20]]}]}"#;
    [
        record("bridge", &bridge, Some(([-1_400, 1_000, -1_500], true)), ""),
        record("cage", CAGE, Some(([1_500, 1_000, 3_500], true)), ""),
        record("wall", wall, None, ""),
        record("cover", cover, None, ""),
    ]
}

/// What stands of `thing` by the world's own log: whether it is on, how many boxes it has and how far the first reaches
/// up, and whether its floor is there.
fn stands(w: &Seeded, thing: Id) -> (bool, usize, Option<u64>, bool) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let h = t.handle(thing).expect("it is there");
    let fields = t.node(h).unwrap().fields().clone();
    let boxes = match fields.get(&F_SOLIDS) {
        Some(Value::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    let high = boxes.first().and_then(|r| match r {
        Value::Array(r) => match r[6] {
            Value::Uint(h) => Some(h),
            _ => None,
        },
        _ => None,
    });
    let floor = t.children(h).unwrap_or(&[]).iter().any(|c| {
        let f = t.node(*c).unwrap().fields().clone();
        let there = matches!(f.get(&F_SURFACES), Some(Value::Array(rows)) if !rows.is_empty());
        f.contains_key(&F_LEVEL) && there
    });
    let on = fields.get(&STATE) == Some(&Value::Uint(1));
    (on, boxes.len(), high, floor)
}

/// Asks `verb` of `body` on its own socket, of a thing or with words; [`socket_end`] hears how it ends.
fn asks(
    s: &mut UnixStream,
    w: &Seeded,
    (body, sequence): (Id, u64),
    verb: &str,
    of: Result<Id, &str>,
) {
    let words = |t: &str| {
        let words = Value::Bytes(t.as_bytes().to_vec());
        BTreeMap::from([(
            1,
            Value::Map(BTreeMap::from([(worldd::words::WORDS, words)])),
        )])
    };
    let i = Intent {
        actor: Actor::Soul(body),
        verb: Name::new(verb).unwrap(),
        target: of.ok().map(Target::Node),
        parameters: of.err().map(words).unwrap_or_default(),
        sequence,
        basis: basis(w.root.scope(), 0),
        expiry: answers::now() + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&i.to_value()).unwrap();
    s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&bytes).unwrap();
}

/// Places a thing of `kind` in `parent` at `at`, mm, on it where it is a place to stand on.
fn place(kind: &str, (parent, on): (Id, bool), at: [i64; 3], fields: BTreeMap<u64, Value>) -> Op {
    Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(parent),
        at: Spot {
            slot: None,
            position: Vec3::new(at[0] * 1_000, at[1] * 1_000, at[2] * 1_000),
            orientation: Quat::IDENTITY,
            support: match on {
                true => Support::Surface {
                    surface: parent,
                    height: at[1] * 1_000,
                },
                false => Support::None,
            },
        },
        audience: Audience::Everyone,
        fields,
    }
}

/// The world, the creator's four things in it and two Souls, each on its own socket.
struct Yard {
    w: Seeded,
    socket: PathBuf,
    served: Option<Served>,
    ws: Option<Ws>,
    actor: Actor,
    edits: u64,
    version: u64,
    kinds: Vec<String>,
    things: Vec<Id>,
    souls: Vec<UnixStream>,
    asked: [u64; 2],
}

impl Yard {
    /// The bridge from z = 0 over the ditch, the cage at (-20, -20), the wall at (20, -20) and the cover at (0, -20).
    async fn new(tag: &str) -> Yard {
        let d = scratch(tag);
        let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let w = seed_entries(&d, &ditched(), 2, (0, -4), Some(&entries));
        let (c, actor) = creator(0xd9);
        static_creator(&w, c);
        let mut y = Yard {
            w,
            socket: d.join("s"),
            served: None,
            ws: None,
            actor,
            edits: 0,
            version: 0,
            kinds: Vec::new(),
            things: Vec::new(),
            souls: Vec::new(),
            asked: [0; 2],
        };
        y.serves().await;
        for text in records() {
            y.defines(&text).await;
        }
        for (k, [x, z]) in [[0, 0], [-20, -20], [20, -20], [0, -20]]
            .into_iter()
            .enumerate()
        {
            y.puts(k, [x, z], BTreeMap::new()).await;
        }
        y
    }

    /// Defines one more kind of the creator's own.
    async fn defines(&mut self, text: &str) {
        let read = defined::read(text.as_bytes(), &|_| false).expect("a creator's record");
        let fields = BTreeMap::from([(defined::ENTRY, Value::Bytes(read.bytes))]);
        let kind = place(&defined::kind().0, (self.w.root, false), [0; 3], fields);
        let got = self.edit(vec![kind]).await;
        assert_eq!(got.kind, 1, "a kind is defined: {got:?}");
        self.kinds.push(read.full);
    }

    /// Puts one more thing of the `k`th kind on the ground.
    async fn puts(&mut self, k: usize, [x, z]: [i64; 2], fields: BTreeMap<u64, Value>) {
        let op = place(
            &self.kinds[k],
            (self.w.ground, true),
            [x * 1_000, 0, z * 1_000],
            fields,
        );
        let got = self.edit(vec![op]).await;
        assert_eq!(got.kind, 1, "{} stands: {got:?}", self.kinds[k]);
        self.things.push(got.names[&1]);
    }

    /// Puts a hedge of 5 m a side round `cx` and `cz`, mm, with a gate to +z that is opened by whoever locked it.
    async fn hedges(&mut self, cx: i64, cz: i64) {
        let [hedge, gate, _] = super::passing::records(super::passing::Lock::Keeper);
        for text in [hedge, gate] {
            self.defines(&text).await;
        }
        let line = |points: &[[i64; 2]]| {
            let point = |p: &[i64; 2]| Value::Array(vec![int(p[0]), int(p[1])]);
            Value::Array(points.iter().map(point).collect())
        };
        let ring = [[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]]
            .map(|[x, z]| [cx + x * 2_500, cz + z * 2_500]);
        let side = |by: i64| ring.map(|[x, z]| [x, z + by]);
        let mut ribbon = side(1_500).to_vec();
        ribbon.extend(side(-1_500).into_iter().rev());
        let laid = BTreeMap::from([
            (F_LINE, line(&ring)),
            (F_LINE_WIDTH, int(3_000)),
            (F_OUTLINE, line(&ribbon)),
        ]);
        let ground = (self.w.ground, true);
        let [.., hedge, gate] = self.kinds.as_slice() else {
            panic!("both are defined")
        };
        let hedge = place(hedge, ground, [0; 3], laid);
        let mut door = place(gate, ground, [cx, 0, cz + 2_500], BTreeMap::new());
        if let Op::Place { name, .. } = &mut door {
            *name = 2;
        }
        let got = self.edit(vec![hedge, door]).await;
        assert_eq!(got.kind, 1, "the winch is hedged in: {got:?}");
        self.things.push(got.names[&2]);
    }

    async fn serves(&mut self) {
        let served = serve_with(&self.w, &self.socket, None);
        served.line("listening ", 120);
        let (url, tokens) = gateway(&self.socket, &[self.actor]).await;
        self.ws = Some(sign_in(&url, &tokens[0]).await);
        self.served = Some(served);
        self.souls = (0..2)
            .map(|_| {
                let s = connect_socket(&self.socket);
                s.set_read_timeout(Some(Duration::from_secs(90))).unwrap();
                s
            })
            .collect();
    }

    async fn ask(&mut self, asked: Asked) -> Got {
        self.edits += 1;
        // The creator has looked again: Souls have changed things since its last edit.
        self.version = self.version.max(served_copy(&self.w).0.version());
        let i = asked_intent(&self.w, self.actor, self.edits, self.version, &asked);
        let got = send(self.ws.as_mut().unwrap(), i).await.0;
        self.version = got.version.max(self.version);
        got
    }

    async fn edit(&mut self, ops: Vec<Op>) -> Got {
        self.ask(Asked::Batch(ops, None)).await
    }

    fn walks(&mut self, who: usize, x: i64, z: i64) -> Got {
        self.asked[who] += 1;
        let (body, n) = (self.w.souls[who], self.asked[who]);
        walk(&mut self.souls[who], &self.w, body, n, x * M, z * M);
        socket_end(&mut self.souls[who])
    }

    /// The first child of `of` that is `like` it, and its kind.
    fn child(&self, of: Id, like: impl Fn(&replica::tree::NodeRef<'_>) -> bool) -> (Id, String) {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let kids = t.children(t.handle(of).unwrap()).unwrap().iter();
        let found = kids.map(|c| t.node(*c).unwrap()).find(|n| like(n));
        let found = found.expect("it has one");
        (found.id(), found.kind().as_str().to_owned())
    }

    /// The kind of the chair that the world begins with.
    fn chair(&self) -> String {
        let like = |n: &replica::tree::NodeRef<'_>| n.kind().as_str().starts_with("eden:chair");
        self.child(self.w.ground, like).1
    }

    /// Has a Soul ask for an act; [`Yard::hears`] says how it ends.
    fn asks(&mut self, who: usize, verb: &str, thing: usize) {
        self.asked[who] += 1;
        let (body, n) = (self.w.souls[who], self.asked[who]);
        let verb = format!("mine:{verb}");
        let on = self.things[thing];
        asks(&mut self.souls[who], &self.w, (body, n), &verb, Ok(on));
    }

    /// Soul `who` takes `name`, which everybody reads.
    fn names(&mut self, who: usize, name: &str) {
        self.asked[who] += 1;
        let (body, n) = (self.w.souls[who], self.asked[who]);
        let s = &mut self.souls[who];
        asks(s, &self.w, (body, n), answers::DESCRIBE, Err(name));
        assert_eq!(self.hears(who).kind, 1, "it is called {name}");
    }

    fn hears(&mut self, who: usize) -> Got {
        socket_end(&mut self.souls[who])
    }

    fn acts(&mut self, who: usize, verb: &str, thing: usize) -> Got {
        self.asks(who, verb, thing);
        self.hears(who)
    }

    /// Waits until thing `thing` stands as `want`, a minute at most.
    fn until(&self, thing: usize, want: (bool, usize, Option<u64>, bool)) {
        let end = Instant::now() + Duration::from_secs(60);
        while stands(&self.w, self.things[thing]) != want {
            let is = stands(&self.w, self.things[thing]);
            assert!(Instant::now() < end, "it is {is:?}, not {want:?}");
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

const IS_UP: (bool, usize, Option<u64>, bool) = (false, 3, Some(3_000), false);
const IS_DOWN: (bool, usize, Option<u64>, bool) = (true, 2, Some(3_000), true);

/// Up, nobody crosses the ditch; down, a Soul walks over; with a Soul on it, it goes up neither for a Soul nor by itself,
/// and the Soul is named. Once it has gone, what goes up by itself does.
#[tokio::test(flavor = "multi_thread")]
async fn i11564_a_creators_drawbridge_is_walked_when_it_is_down_and_goes_up_under_nobody() {
    let mut y = Yard::new("i11564-bridge").await;
    y.until(0, IS_UP);
    let got = y.walks(0, 0, 12);
    println!("ROW up: {} {}", got.kind, got.reason);
    assert_eq!(got.kind, 2, "it is over the ditch: {got:?}");

    let got = y.acts(1, "turn_on", 0);
    assert_eq!(got.kind, 1, "it comes down: {got:?}");
    y.until(0, IS_DOWN);
    let got = y.walks(0, 0, 12);
    println!("ROW down: {} {}", got.kind, got.reason);
    assert_eq!(got.kind, 1, "it walks over: {got:?}");

    assert_eq!(y.walks(0, 0, 6).kind, 1, "it stops on the bridge");
    let got = y.acts(1, "turn_off", 0);
    println!("ROW on it: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    let named = show(body_of(&y.w, y.w.souls[0]));
    assert!(got.detail.contains(&named), "{} names {named}", got.detail);
    y.until(0, IS_DOWN);

    // By itself after 3 s: not while the Soul is on it.
    assert_eq!(y.acts(1, "visit", 0).kind, 1);
    std::thread::sleep(Duration::from_secs(5));
    y.until(0, IS_DOWN);
    // Nor while it is on the smaller bank, which has no other way out; back on the other it goes up.
    assert_eq!(y.walks(0, 0, 12).kind, 1, "it goes on");
    let got = y.acts(1, "turn_off", 0);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    assert_eq!(y.walks(0, 0, -4).kind, 1, "it comes back over");
    y.until(0, IS_UP);
    let got = y.walks(0, 0, 12);
    assert_eq!(got.kind, 2, "it is over the ditch: {got:?}");

    // Not from under a thing that lies on it, either.
    let bridge = y.things[0];
    let set = |node: Id, field: u64, to: u64| Op::Set {
        node: Ref::Node(node),
        field,
        to: Value::Uint(to),
    };
    assert_eq!(y.acts(1, "turn_on", 0).kind, 1);
    y.until(0, IS_DOWN);
    let floor = y.child(bridge, |n| n.fields().contains_key(&F_LEVEL)).0;
    let on = place(&y.chair(), (floor, true), [0, 100, 6_000], BTreeMap::new());
    let got = y.edit(vec![on.clone()]).await;
    assert_eq!(got.kind, 1, "a chair stands on it: {got:?}");
    let chair = Ref::Node(got.names[&1]);
    let got = y.acts(1, "turn_off", 0);
    println!(
        "ROW a chair on it: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "something-on-it"));
    // An edit that takes it away and puts the bridge up does both, and so does the undo of one that did the reverse.
    let got = y
        .edit(vec![Op::Remove { node: chair }, set(bridge, STATE, 0)])
        .await;
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(0, IS_UP);
    let got = y.edit(vec![set(bridge, STATE, 1), on]).await;
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(0, IS_DOWN);
    let got = y.ask(Asked::Undo).await;
    println!(
        "ROW both undone: {} {} {:?}",
        got.kind, got.reason, got.left
    );
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(0, IS_UP);

    // The creator puts it down by an edit, and takes that back.
    let got = y.edit(vec![set(bridge, STATE, 1)]).await;
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(0, IS_DOWN);
    for z in [12, -4] {
        assert_eq!(y.walks(0, 0, z).kind, 1, "it goes over to {z}");
    }
    let got = y.ask(Asked::Undo).await;
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(0, IS_UP);
}

/// A cage doesn't shut on who is in it. A wall as big as its thing stands after a restart as before. A size taken back
/// after an act gives what stands now at that size.
#[tokio::test(flavor = "multi_thread")]
async fn i11564_nobody_is_shut_in_and_what_stands_is_there_after_a_restart_and_an_undo() {
    let mut y = Yard::new("i11564-cage").await;
    let shut = (true, 4, Some(2_400), false);
    assert_eq!(y.walks(0, -20, -20).kind, 1, "it goes into the cage");
    let got = y.acts(1, "turn_on", 1);
    println!("ROW in it: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    let named = show(body_of(&y.w, y.w.souls[0]));
    assert!(got.detail.contains(&named), "{} names {named}", got.detail);
    assert_eq!(y.walks(0, -20, -14).kind, 1, "it comes out");
    assert_eq!(y.acts(1, "turn_on", 1).kind, 1);
    y.until(1, shut);
    let got = y.walks(0, -20, -20);
    assert_eq!(got.kind, 2, "it is in the shut cage: {got:?}");

    // What lies on a wall that always stands is in the way of no other size.
    let ground = (y.w.ground, true);
    let on = place(
        &y.chair(),
        ground,
        [-21_950, 2_400, -20_000],
        BTreeMap::new(),
    );
    let got = y.edit(vec![on]).await;
    assert_eq!(got.kind, 1, "a chair stands on the wall: {got:?}");
    let cage = y.things[1];
    for (to, high) in [(900_000, 2_160), (1_000_000, 2_400)] {
        let to = Op::Set {
            node: Ref::Node(cage),
            field: F_SCALE,
            to: Value::Uint(to),
        };
        let got = y.edit(vec![to]).await;
        println!("ROW resized under a chair: {} {}", got.kind, got.reason);
        assert_eq!(got.kind, 1, "{got:?}");
        y.until(1, (true, 4, Some(high), false));
    }

    // A cover over the place that it is at itself: nothing lies on it.
    y.until(3, (false, 1, Some(20), false));
    let got = y.acts(1, "turn_on", 3);
    assert_eq!(got.kind, 1, "it is taken away: {got:?}");
    y.until(3, (true, 0, None, false));

    // A wall of the thing's whole size, and what lies in no box of it.
    let there = |high| (true, 1, Some(high), false);
    y.until(2, (false, 0, None, false));
    let size = |to: u64| Op::Set {
        node: Ref::Node(y.things[2]),
        field: F_SCALE,
        to: Value::Uint(to),
    };
    let (half, less, whole) = (size(500_000), size(800_000), size(1_000_000));
    for to in [less, half] {
        let got = y.edit(vec![to]).await;
        assert_eq!(got.kind, 1, "{got:?}");
    }
    assert_eq!(y.acts(1, "turn_on", 2).kind, 1);
    y.until(2, there(1_000));
    let got = y.ask(Asked::Undo).await;
    println!("ROW undone: {} {} {:?}", got.kind, got.reason, got.left);
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(2, there(1_600));
    let got = y.edit(vec![whole]).await;
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(2, there(2_000));

    (y.ws, y.served) = (None, None);
    y.serves().await;
    y.until(2, there(2_000));
    y.until(1, shut);
    // Placed as it is to stand, and two that change at the same moment.
    y.puts(2, [40, -20], BTreeMap::from([(STATE, Value::Uint(1))]))
        .await;
    y.until(4, there(2_000));
    y.asks(0, "turn_off", 4);
    y.asks(1, "turn_off", 2);
    assert_eq!([y.hears(0).kind, y.hears(1).kind], [1, 1]);
    y.until(4, (false, 0, None, false));
    y.until(2, (false, 0, None, false));
    assert_eq!(y.acts(1, "turn_off", 1).kind, 1);
    y.until(1, (false, 3, Some(2_400), false));
}

/// A gate shuts on who can open it again from inside, as a castle's does at night, and on nobody who stands under it. Who
/// is inside and has no key to what opens it is named, with that.
#[tokio::test(flavor = "multi_thread")]
async fn i11564_a_gate_shuts_on_who_can_open_it_from_inside() {
    let mut y = Yard::new("i11564-gate").await;
    let (open, shut) = (
        (false, 3, Some(2_400), false),
        (true, 4, Some(2_400), false),
    );
    let winch = Some(([1_000, 1_000, -1_000], false));
    let key = r#"{"need":"hand","holds":"eden:chair"}"#;
    y.defines(&record("keep", CAGE, winch, "")).await;
    y.defines(&record("vault", CAGE, winch, key)).await;
    y.puts(4, [-20, -40], BTreeMap::new()).await;
    y.puts(5, [20, -40], BTreeMap::new()).await;

    // Not while it stands under it; once it is inside, where the winch is.
    assert_eq!(y.walks(0, -20, -38).kind, 1, "it stands in the gate");
    y.names(0, "Wren");
    let id = show(body_of(&y.w, y.w.souls[0]));
    let got = y.acts(1, "turn_on", 4);
    println!("ROW under it: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-bury"));
    let says = "Wren stands where the keep would close";
    assert!(got.detail.starts_with(says), "{} says {says}", got.detail);
    assert!(!got.detail.contains(&id), "{} has no id", got.detail);
    y.until(4, open);
    assert_eq!(y.walks(0, -20, -40).kind, 1, "it goes in");
    let got = y.acts(1, "turn_on", 4);
    println!("ROW inside: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 1, "it shuts on who can open it: {got:?}");
    y.until(4, shut);
    let got = y.walks(0, -20, -34);
    assert_eq!(got.kind, 2, "it is shut: {got:?}");
    let got = y.acts(0, "turn_off", 4);
    assert_eq!(got.kind, 1, "it opens it again: {got:?}");
    y.until(4, open);
    assert_eq!(y.walks(0, -20, -34).kind, 1, "it comes out");

    // The same gate where the winch takes a key.
    assert_eq!(y.walks(0, 20, -40).kind, 1, "it goes in");
    let got = y.acts(1, "turn_on", 5);
    println!("ROW no key: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    let says = "Wren would be shut in: the vault is opened again by `turn_off`, and Wren holds no chair; nothing changed; next: ask again once Wren is out";
    assert_eq!(got.detail, says);
    y.until(5, open);

    // In a castle whose gate is shut, a cell whose winch is outside it shuts on nobody either, though who is in it had no
    // way out before; one with its winch inside does.
    let (yard, outside) = ([6_000, 1_000, 6_000], [1_500, 1_000, 3_500]);
    y.defines(&record("castle", CASTLE, Some((yard, false)), ""))
        .await;
    y.defines(&record("cell", CAGE, Some((outside, false)), ""))
        .await;
    y.puts(6, [-44, -12], BTreeMap::new()).await;
    y.puts(7, [-47, -15], BTreeMap::new()).await;
    y.puts(4, [-41, -15], BTreeMap::new()).await;
    assert_eq!(y.walks(0, -47, -15).kind, 1, "it goes into the cell");
    let got = y.acts(1, "turn_on", 6);
    assert_eq!(
        got.kind, 1,
        "the castle shuts, its winch is in the yard: {got:?}"
    );
    let got = y.acts(1, "turn_on", 7);
    println!(
        "ROW in the cell: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    assert!(got.detail.contains("Wren"), "{} names it", got.detail);
    y.until(7, open);
    assert_eq!(y.walks(0, -41, -15).kind, 1, "it goes into the other");
    let got = y.acts(1, "turn_on", 8);
    assert_eq!(got.kind, 1, "its winch is inside: {got:?}");
    y.until(8, shut);
    // It comes all the way out again by itself.
    for (thing, z) in [(8, -8), (6, -1)] {
        let got = y.acts(0, "turn_off", thing);
        assert_eq!(got.kind, 1, "it opens {thing}: {got:?}");
        assert_eq!(y.walks(0, -41, z).kind, 1, "it comes out to {z}");
    }
}

/// A shut gate keeps out who comes and lets them in once it is open. And a castle's gate doesn't shut on somebody whom a
/// locked door keeps from its winch, nor on one behind that door, who could go out by it and not in again; on who locked
/// that door it does, and they let themselves out.
#[tokio::test(flavor = "multi_thread")]
async fn i11564_a_shut_gate_keeps_out_and_no_locked_door_is_between_who_is_in_and_the_winch() {
    let mut y = Yard::new("i11564-locked").await;
    assert_eq!(y.walks(0, -20, -14).kind, 1, "it stands before the cage");
    for _ in 0..2 {
        assert_eq!(y.acts(1, "turn_on", 1).kind, 1, "it shuts");
        let got = y.walks(0, -20, -20);
        println!("ROW before a shut gate: {} {}", got.kind, got.reason);
        assert_eq!(got.kind, 2, "it is in the shut cage: {got:?}");
        assert_eq!(y.acts(1, "turn_off", 1).kind, 1, "it opens");
        assert_eq!(y.walks(0, -20, -20).kind, 1, "it goes in");
        assert_eq!(y.walks(0, -20, -14).kind, 1, "it comes out");
    }

    // A castle, its winch within a hedge whose gate is opened by whoever locked it.
    let winch = Some(([1_000, 1_000, -1_000], false));
    y.defines(&record("castle", CASTLE, winch, "")).await;
    y.puts(4, [-44, -12], BTreeMap::new()).await;
    y.hedges(-44_000, -12_000).await;
    let (open, shut) = (
        (false, 3, Some(2_400), false),
        (true, 4, Some(2_400), false),
    );
    let way = "couldn't get to where that is done";

    assert_eq!(y.acts(1, "lock", 5).kind, 1, "the other locks it");
    assert_eq!(y.walks(0, -49, -12).kind, 1, "it goes into the yard");
    let got = y.walks(0, -44, -12);
    assert_eq!((got.kind, got.reason.as_str()), (2, "walk.door-locked"));
    let got = y.acts(1, "turn_on", 4);
    println!(
        "ROW a locked door before the winch: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    assert!(got.detail.contains(way), "{} says {way}", got.detail);
    y.until(4, open);

    // By the winch, and the door locked behind it.
    assert_eq!(y.acts(1, "unlock", 5).kind, 1);
    assert_eq!(y.walks(0, -44, -12).kind, 1, "it goes to the winch");
    assert_eq!(y.acts(1, "lock", 5).kind, 1);
    let got = y.acts(1, "turn_on", 4);
    println!(
        "ROW behind the locked door: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    y.until(4, open);

    // It has locked the door itself: the castle shuts, and it lets itself out from the yard.
    assert_eq!(y.acts(1, "unlock", 5).kind, 1);
    assert_eq!(y.acts(0, "lock", 5).kind, 1, "it locks it itself");
    assert_eq!(y.walks(0, -49, -12).kind, 1, "it goes to the yard");
    let got = y.acts(1, "turn_on", 4);
    println!(
        "ROW its own door: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.kind, 1, "it shuts on who can open it: {got:?}");
    y.until(4, shut);
    assert_eq!(y.walks(0, -44, -1).kind, 2, "it is shut in");
    assert_eq!(y.acts(0, "turn_off", 4).kind, 1, "it opens it again");
    y.until(4, open);
    assert_eq!(y.walks(0, -44, -1).kind, 1, "it comes out");
}

/// A gate that really shuts, whole, as the creators' guide gives it: two posts, bars that stand between them while it is
/// shut, a winch behind it.
const PORTCULLIS: &str = r##"{"format": "souls-entry/1", "kind": "castle:portcullis", "owner": "thing",
 "state": {"shut": {"n": 28, "type": "bool", "default": false, "audience": {"rule": "everyone"}}},
 "points": {"by_winch": {"role": "stand", "at_mm": [700, 0, -1400], "yaw_mdeg": 90000},
  "winch": {"role": "contact", "at_mm": [1300, 1000, -1400]}},
 "geometry": {"bounds_mm": [4000, 5200, 3000],
  "solids_mm": [[-1800, 0, 200, 200, 0, 0, 3000], [1800, 0, 200, 200, 0, 0, 3000]],
  "while": [{"field": "shut", "is": ["true"], "solids_mm": [[0, 0, 1600, 60, 0, 0, 2600]]}]},
 "forms": {
  "lower": {"who": "anyone", "starts": "act", "needs": [{"need": "state", "field": "shut", "is": false}],
   "steps": [{"step": "walk_to", "point": "by_winch"}, {"step": "move", "move": "press", "at": "winch"}],
   "effects": [{"change": "set", "field": "shut", "to": true, "event": "lowered"}]},
  "raise": {"who": "anyone", "starts": "act", "needs": [{"need": "state", "field": "shut", "is": true}],
   "steps": [{"step": "walk_to", "point": "by_winch"}, {"step": "move", "move": "press", "at": "winch"}],
   "effects": [{"change": "set", "field": "shut", "to": false, "event": "raised"}]}},
 "looks": {
  "shape": {"palette": {"stone": "#8b8578", "iron": "#3d3f42"}, "shapes": [
   {"kind": "box", "at": [-1800, 1500, 0], "size": [400, 3000, 400], "tint": "stone"},
   {"kind": "box", "at": [1800, 1500, 0], "size": [400, 3000, 400], "tint": "stone"},
   {"kind": "box", "at": [0, 1300, 0], "size": [3200, 2600, 120], "tint": "iron", "role": "bars"}]},
  "table": [{"part": "bars", "field": "shut", "do": "slide", "axis": "y", "at": {"true": 0, "false": 2600}, "over_us": 1500000}]},
 "text": {"card": "A castle's gate: raise it or lower it at the winch.", "gate": "gate"},
 "card": {"text": "card", "category": "gate"}}"##;

/// The guide's own gate before a yard with no other way in: shut from inside it keeps the one before it out, who can't
/// raise it from there either, as its acts walk to a place inside first; raised, they walk in.
#[tokio::test(flavor = "multi_thread")]
async fn i11564_the_gate_of_the_guide_keeps_out_who_comes_until_it_is_raised() {
    let mut y = Yard::new("i11564-guide").await;
    y.defines(PORTCULLIS).await;
    // Before the open side of the cage, which stays open.
    let op = place(
        &y.kinds[4],
        (y.w.ground, true),
        [-20_000, 0, -17_800],
        BTreeMap::new(),
    );
    let got = y.edit(vec![op]).await;
    assert_eq!(got.kind, 1, "the gate stands: {got:?}");
    y.things.push(got.names[&1]);
    y.until(4, (false, 2, Some(3_000), false));
    assert_eq!(y.walks(0, -20, -20).kind, 1, "it goes in");
    assert_eq!(y.walks(1, -20, -14).kind, 1, "the other stays before it");
    let got = y.acts(0, "lower", 4);
    assert_eq!(got.kind, 1, "it shuts on who can raise it: {got:?}");
    y.until(4, (true, 3, Some(3_000), false));
    let got = y.walks(1, -20, -20);
    println!("ROW the guide's gate shut: {} {}", got.kind, got.reason);
    assert_eq!(got.kind, 2, "it keeps out: {got:?}");
    let got = y.acts(1, "raise", 4);
    println!(
        "ROW raised from outside: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.kind, 2, "the winch is behind it: {got:?}");
    let got = y.acts(0, "raise", 4);
    assert_eq!(got.kind, 1, "who is inside raises it: {got:?}");
    y.until(4, (false, 2, Some(3_000), false));
    assert_eq!(y.walks(1, -20, -18).kind, 1, "it lets the other in");

    // Shut again, and its creator opens it from anywhere, by an edit of its state.
    assert_eq!(y.walks(1, -21, -21).kind, 1, "it goes clear of the bars");
    assert_eq!(y.acts(0, "lower", 4).kind, 1);
    y.until(4, (true, 3, Some(3_000), false));
    let raised = Op::Set {
        node: Ref::Node(y.things[4]),
        field: STATE,
        to: Value::Uint(0),
    };
    assert_eq!(y.edit(vec![raised]).await.kind, 1, "its creator raises it");
    y.until(4, (false, 2, Some(3_000), false));
    assert_eq!(y.walks(1, -20, -14).kind, 1, "it goes out");
}

/// #11730: while a castle stands shut with somebody inside, no edit bars their way to its winch, by a thing at it or a
/// wall before it; the same thing beside it stands. Once it is open, the wall does too. A lid that came down over somebody is
/// no other matter.
#[tokio::test(flavor = "multi_thread")]
async fn i11730_the_way_to_what_opens_it_stays_free_for_who_is_shut_in() {
    let mut y = Yard::new("i11730-way").await;
    let load = r#"{"bounds_mm":[900,1000,900],"solids_mm":[[0,0,450,450,0,0,1000]]}"#;
    let wall = r#"{"bounds_mm":[15800,2400,200],"solids_mm":[[0,0,7900,100,0,0,2400]]}"#;
    let lid = r#"{"bounds_mm":[4000,2400,4000],"solids_mm":[],"while":[{"field":"on","is":["false"],"solids_mm":[[-1950,0,50,2000,0,0,2400],[1950,0,50,2000,0,0,2400],[0,-1950,2000,50,0,0,2400],[0,1950,2000,50,0,0,2400]]}]}"#;
    let winch = |at: i64| Some(([at, 1_000, -at], false));
    y.defines(&record("castle", CASTLE, winch(5_000), "")).await;
    y.defines(&record("box", load, None, "")).await;
    y.defines(&record("fence", wall, None, "")).await;
    let handle = Some(([1_000, 1_000, -1_000], true));
    y.defines(&record("lid", lid, handle, "")).await;
    y.puts(4, [-44, -12], BTreeMap::new()).await;
    let (open, shut) = (
        (false, 3, Some(2_400), false),
        (true, 4, Some(2_400), false),
    );
    let who = show(body_of(&y.w, y.w.souls[0]));
    let refused = |got: &Got| {
        println!("ROW {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
        let says = format!("Soul {who} is shut in");
        assert!(got.detail.contains(&says), "{} says {says}", got.detail);
    };
    let put = |y: &Yard, k: usize, [x, z]: [i64; 2]| {
        let at = [x * 1_000, 0, z * 1_000];
        place(&y.kinds[k], (y.w.ground, true), at, BTreeMap::new())
    };

    assert_eq!(y.walks(0, -44, -8).kind, 1, "it goes in");
    assert_eq!(y.acts(1, "turn_on", 4).kind, 1, "it shuts");
    y.until(4, shut);
    let (at_it, before_it) = (put(&y, 5, [-39, -17]), put(&y, 6, [-44, -14]));
    refused(&y.edit(vec![at_it]).await);
    refused(&y.edit(vec![before_it.clone()]).await);
    y.puts(5, [-48, -10], BTreeMap::new()).await;
    assert_eq!(y.acts(0, "turn_off", 4).kind, 1, "it opens it again");
    y.until(4, open);
    assert_eq!(y.walks(0, -44, -1).kind, 1, "it comes out");
    let got = y.edit(vec![before_it]).await;
    assert_eq!(got.kind, 1, "nobody is shut in: {got:?}");

    // The lid, put there while it is up, and let down by who stands under it.
    let up = BTreeMap::from([(STATE, Value::Uint(1))]);
    y.puts(7, [20, -44], up).await;
    assert_eq!(y.walks(0, 19, -43).kind, 1, "it stands there");
    let last = y.things.len() - 1;
    assert_eq!(y.acts(0, "turn_off", last).kind, 1, "it comes down");
    y.until(last, (false, 4, Some(2_400), false));
    assert_eq!(y.walks(0, 19, -43).kind, 1, "it goes to the other corner");
    let at_it = put(&y, 5, [21, -45]);
    refused(&y.edit(vec![at_it]).await);
    y.puts(5, [24, -44], BTreeMap::new()).await;
    assert_eq!(y.acts(0, "turn_on", last).kind, 1, "it lifts it");
    assert_eq!(y.walks(0, 20, -36).kind, 1, "it comes out");
}

/// #11730: a door on the way to the winch is locked by nobody else while somebody is shut in; by them it is.
#[tokio::test(flavor = "multi_thread")]
async fn i11730_nobody_locks_the_way_to_the_winch_on_who_is_shut_in() {
    let mut y = Yard::new("i11730-lock").await;
    let winch = Some(([1_000, 1_000, -1_000], false));
    y.defines(&record("castle", CASTLE, winch, "")).await;
    y.puts(4, [-44, -12], BTreeMap::new()).await;
    y.hedges(-44_000, -12_000).await;
    let (open, shut) = (
        (false, 3, Some(2_400), false),
        (true, 4, Some(2_400), false),
    );
    y.names(0, "Wren");
    assert_eq!(y.walks(0, -49, -12).kind, 1, "it goes into the yard");
    assert_eq!(y.acts(1, "turn_on", 4).kind, 1, "it shuts");
    y.until(4, shut);
    let got = y.acts(1, "lock", 5);
    println!("ROW a lock: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-cut-off"));
    let says = "Wren is shut in";
    assert!(got.detail.contains(says), "{} says {says}", got.detail);
    assert_eq!(y.acts(0, "lock", 5).kind, 1, "it locks it itself");
    assert_eq!(y.acts(0, "turn_off", 4).kind, 1, "it opens it again");
    y.until(4, open);
    assert_eq!(y.acts(0, "unlock", 5).kind, 1);
    assert_eq!(y.acts(1, "lock", 5).kind, 1, "nobody is shut in");
}

/// #11730: a crate that somebody sets down where it would bar the winch goes to the next place where it bars nothing, and
/// the other who is shut in opens the castle all the same.
#[tokio::test(flavor = "multi_thread")]
async fn i11730_a_crate_set_down_by_the_winch_leaves_the_way_to_it() {
    let winch = Some(([5_000, 1_000, -5_000], false));
    let castle = record("castle", CASTLE, winch, "").replace("mine:", "test:");
    let load = r#"{ "format": "souls-entry/1", "kind": "test:crate", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "points": { "grip": { "role": "grip", "at_mm": [0, 500, 0] } },
  "geometry": { "bounds_mm": [900, 1000, 900], "solids_mm": [[0, 0, 450, 450, 0, 0, 1000]] },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } } }"#;
    let kinds = [("castle", castle.as_str()), ("crate", load)];
    let things = [
        ("castle", "test:castle", At::Ground(-29, 31)),
        ("crate", "test:crate", At::Ground(-32, 32)),
    ];
    let mut r = room_of("i11730-crate", &kinds, &things).await;
    r.done(0, "test:take", "crate", &[]);
    r.done(1, "test:turn_on", "castle", &[]);
    // Its winch is at (-24, 26).
    r.hands[0].walk_to(r.w.ground, v3(-24_000_000, 0, 27_000_000));
    let got = socket_end(&mut r.hands[0].s);
    assert_eq!(got.kind, 1, "it goes to the winch: {got:?}");
    let here = Value::Text(Name::new("place:here").unwrap());
    let to = BTreeMap::from([(1, here)]);
    let got = r.hands[0].act("hands:set-down", r.made["crate"], to);
    println!("ROW set down: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!(got.kind, 1, "there is room beside it: {got:?}");
    println!("ROW it lies at {:?}", r.at("crate"));
    r.done(1, "test:turn_off", "castle", &[]);
}
