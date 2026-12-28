//! #11564: what stands of a creator's own thing follows its state, in a served world: a drawbridge over a ditch, a cage
//! with a door that is no doorway, a wall that slides in.
use super::*;
use replica::kinds::defined;
use replica::kinds::follows::{F_LEVEL, F_SURFACES};
use replica::kinds::solid::F_SOLIDS;
use replica::tree::F_SCALE;
use replica::world_model::show;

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

/// A thing whose state `on` its forms `turn_on` and `turn_off` set, and `visit` for 3 s.
fn record(kind: &str, geometry: &str) -> String {
    let set = |to: bool, who: &str, starts: &str, more: &str| {
        format!(
            r#"{{"who":"{who}","starts":"{starts}","needs":[],"steps":[],"effects":[{{"change":"set","field":"on","to":{to},"event":"turned"}}{more}]}}"#
        )
    };
    let timer = r#",{"change":"timer","form":"by_itself","after_us":3000000}"#;
    format!(
        r#"{{"format":"souls-entry/1","kind":"mine:{kind}","owner":"thing","state":{{"on":{{"n":{STATE},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"geometry":{geometry},"forms":{{"turn_on":{},"turn_off":{},"visit":{},"by_itself":{}}}}}"#,
        set(true, "anyone", "act", ""),
        set(false, "anyone", "act", ""),
        set(true, "anyone", "act", timer),
        set(false, "world", "timer", "")
    )
}

const POSTS: &str = "[-1400,3000,100,100,0,0,3000],[1400,3000,100,100,0,0,3000]";
const UP: &str = "[0,3000,1300,60,0,0,3000]";

/// A drawbridge: down while it is on, else its deck stands up across the way. A cage, open to +z until it is on. A wall
/// as big as the whole thing, there while it is on. A flat cover over the place it is put at, there until it is on.
fn records() -> [String; 4] {
    let bridge = format!(
        r#"{{"bounds_mm":[3000,3000,18000],"solids_mm":[{POSTS}],"while":[{{"field":"on","is":["false"],"solids_mm":[{UP}]}},{{"field":"on","is":["true"],"floors":[{{"top_mm":100,"size_mm":[2400,6000],"at_mm":[0,6000]}}]}}]}}"#
    );
    let cage = r#"{"bounds_mm":[4000,2400,4000],"solids_mm":[[-1950,0,50,2000,0,0,2400],[1950,0,50,2000,0,0,2400],[0,-1950,2000,50,0,0,2400]],"while":[{"field":"on","is":["true"],"solids_mm":[[0,1950,2000,50,0,0,2400]]}]}"#;
    let wall = r#"{"bounds_mm":[2000,2000,400],"solids_mm":[],"while":[{"field":"on","is":["true"],"solids_mm":[[0,0,1000,200,0,0,2000]]}]}"#;
    let cover = r#"{"bounds_mm":[2000,20,2000],"solids_mm":[],"while":[{"field":"on","is":["false"],"solids_mm":[[0,0,1000,1000,0,0,20]]}]}"#;
    [
        record("bridge", &bridge),
        record("cage", cage),
        record("wall", wall),
        record("cover", cover),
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

/// Asks `verb` of `body` on its own socket; [`socket_end`] hears how it ends.
fn asks(s: &mut UnixStream, w: &Seeded, body: Id, sequence: u64, verb: &str, on: Id) {
    let i = Intent {
        actor: Actor::Soul(body),
        verb: Name::new(verb).unwrap(),
        target: Some(Target::Node(on)),
        parameters: BTreeMap::new(),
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
        let root = y.w.root;
        for text in records() {
            let read = defined::read(text.as_bytes(), &|_| false).expect("a creator's record");
            let fields = BTreeMap::from([(defined::ENTRY, Value::Bytes(read.bytes))]);
            let kind = place(&defined::kind().0, (root, false), [0; 3], fields);
            let got = y.edit(vec![kind]).await;
            assert_eq!(got.kind, 1, "a kind is defined: {got:?}");
            y.kinds.push(read.full);
        }
        for (k, [x, z]) in [[0, 0], [-20, -20], [20, -20], [0, -20]].into_iter().enumerate() {
            y.puts(k, [x, z], BTreeMap::new()).await;
        }
        y
    }

    /// Puts one more thing of the `k`th kind on the ground.
    async fn puts(&mut self, k: usize, [x, z]: [i64; 2], fields: BTreeMap<u64, Value>) {
        let op = place(&self.kinds[k], (self.w.ground, true), [x * 1_000, 0, z * 1_000], fields);
        let got = self.edit(vec![op]).await;
        assert_eq!(got.kind, 1, "{} stands: {got:?}", self.kinds[k]);
        self.things.push(got.names[&1]);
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
        asks(&mut self.souls[who], &self.w, body, n, &verb, on);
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
    println!("ROW both undone: {} {} {:?}", got.kind, got.reason, got.left);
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
    let on = place(&y.chair(), ground, [-21_950, 2_400, -20_000], BTreeMap::new());
    let got = y.edit(vec![on]).await;
    assert_eq!(got.kind, 1, "a chair stands on the wall: {got:?}");
    let cage = y.things[1];
    for (to, high) in [(1_100_000, 2_640), (1_000_000, 2_400)] {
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
    y.asks(0, "turn_off", 1);
    y.asks(1, "turn_off", 2);
    assert_eq!([y.hears(0).kind, y.hears(1).kind], [1, 1]);
    y.until(1, (false, 3, Some(2_400), false));
    y.until(2, (false, 0, None, false));
}
