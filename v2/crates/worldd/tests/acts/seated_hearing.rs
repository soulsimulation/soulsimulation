//! #9150: who hears a Soul held in a place is measured from where its place is, never from its thing's origin. The real
//! world clock, its log and the view tier the gateway subscribes to, on the socket's own framing: nothing here tells
//! the tier where anybody is but the world.
use super::*;
use replica::speech::heard;
use std::sync::Arc;
use std::sync::mpsc::channel;
use worldd::views::served;
use worldd::views::subscription::Hub;

/// A thing with two places Souls are held in: where it stands and its places' points in its own axes, µm.
#[derive(Clone)]
struct Held {
    thing: Id,
    kind: &'static str,
    at: Vec3,
    entry: Json,
    points: [Vec3; 2],
}

/// A bench 6.6 m long in the middle of the ground, a place at either end, 3 m from its origin.
fn long_bench() -> Held {
    Held {
        thing: bar(),
        kind: BAR,
        at: Vec3::new(-40_000_000, 0, 30_000_000),
        entry: parse(
            r#"{ "format": "souls-entry/1", "kind": "test:bar", "owner": "thing",
          "points": { "front_1": { "role": "stand", "at_mm": [-3000, 0, 640] },
            "front_2": { "role": "stand", "at_mm": [3000, 0, 640] } },
          "slots": { "west": { "admits": "body", "posture": "sit", "most": 1, "at_mm": [-3000, 450, 0], "stand": "front_1" },
            "east": { "admits": "body", "posture": "sit", "most": 1, "at_mm": [3000, 450, 0], "stand": "front_2" } },
          "geometry": { "bounds_mm": [6600, 450, 500] } }"#,
        )
        .unwrap(),
        points: [
            Vec3::new(-3_000_000, 450_000, 0),
            Vec3::new(3_000_000, 450_000, 0),
        ],
    }
}

/// The acts world's sofa: a second kind, its places half a metre from its origin.
fn the_sofa() -> Held {
    Held {
        thing: sofa(),
        kind: SOFA,
        at: sofa_at(),
        entry: sofa_entry(),
        points: [
            Vec3::new(-500_000, 450_000, 100_000),
            Vec3::new(500_000, 450_000, 100_000),
        ],
    }
}

/// The first walker and the second, in the thing's two places, and who stands by, each at its x on the thing's line.
fn sitters() -> [Id; 2] {
    [w1(), w2()]
}

/// The world as its log last had it: the ground, the thing, a Soul in each of its places, and those standing by.
fn seated_world(held: &Held, standing: &[(Id, i64)]) -> Replica {
    let g = ground();
    let (_, mut floor) = create(g, OPEN_GROUND, zone_place(), Vec3::ZERO);
    if let Change::Create { fields, .. } = &mut floor {
        // Flat tiles from 60 m to 30 m west, 20 m to 40 m along z.
        fields.insert(sim::ground::scene::F_TILE_SIZE, Value::Uint(10_000));
        let tiles = [-6_i64, -5, -4]
            .into_iter()
            .flat_map(|x| [2_u64, 3].map(|z| (x, z)))
            .map(|(x, z)| {
                Value::Array(vec![
                    Value::Nint(x.unsigned_abs() - 1),
                    Value::Uint(z),
                    Value::Bytes(vec![0; 16]),
                    Value::Bytes(vec![0]),
                ])
            })
            .collect();
        fields.insert(sim::ground::scene::F_TILES, Value::Array(tiles));
    }
    let mut changes = vec![
        (zone_place(), floor),
        create(held.thing, held.kind, g, held.at),
    ];
    for (slot, body) in (1..).zip(sitters()) {
        let (_, mut seated) = create(body, BODY, held.thing, Vec3::ZERO);
        if let Change::Create { pose, .. } = &mut seated {
            pose.frame.slot = Some(slot);
            pose.support = Support::Slot;
        }
        changes.push((held.thing, seated));
    }
    for &(body, x) in standing {
        changes.push(create(body, BODY, g, Vec3::new(x, 0, held.at.z)));
    }
    world_of(zone_place(), changes)
}

/// The world's bodies: the two seated as a restart seats them, the rest standing.
fn bodies(held: &Held, standing: &[(Id, i64)]) -> Result<Bodies, replica::effects::Refusal> {
    let r = seated_world(held, standing);
    let g = ground();
    let town = Town::new(
        r.tree().frozen(),
        g,
        Doors::new(r.header().clone(), tree_rules(), r.tree().to_state().next),
    )
    .unwrap();
    let on_ground = Frame {
        node: g,
        slot: None,
    };
    let stand = |body, at: Vec3| {
        town.surfaces[&g]
            .place(body, on_ground, at, Quat::IDENTITY)
            .unwrap()
    };
    let standing: Vec<_> = standing
        .iter()
        .map(|&(body, x)| stand(body, Vec3::new(x, 0, held.at.z)))
        .collect();
    let mut placed = worldd::bodies::Placed::new();
    let mut sat = Vec::new();
    let mut places = Vec::new();
    for ((slot, body), p) in (1..).zip(sitters()).zip(held.points) {
        let at = held.at.plus(p).unwrap();
        sat.push(stand(body, Vec3::new(at.x, 0, at.z + 900_000)));
        placed.insert(
            body,
            (
                Pose {
                    frame: Frame {
                        node: held.thing,
                        slot: Some(slot),
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                },
                Some(sim::controller::Stance::Sit),
            ),
        );
        places.push(sim::slots::PlaceAt {
            thing: held.thing,
            place: replica::moves::Place {
                slot,
                height: 450_000,
                stand: [0, 640_000],
            },
            point: at,
            facing: Quat::IDENTITY,
            floor: g,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        });
    }
    let mut b = Bodies::new(town, 50_000)?;
    for body in standing {
        b.add_body(humanoid(), body)?;
    }
    for body in sat {
        b.add_body_at(humanoid(), body, &placed)?;
    }
    for p in places {
        b.add_place(p)?;
    }
    let refused = b.seat_placed(&placed, &Default::default(), 0);
    assert!(refused.is_empty(), "seated: {refused:?}");
    Ok(b)
}

/// The world served to a gateway that follows every Soul in it, each as its own audience.
pub(super) struct Served {
    world: answers::World,
    gateway: UnixStream,
    /// Each Soul by the number it is subscribed under.
    souls: Vec<Id>,
    tick: i64,
    /// How many ticks go by from one act to the next.
    each: i64,
    sequence: u64,
    /// The number the last read's marker was subscribed under ([`Served::heard`]).
    marker: u64,
}

/// The first number a marker is subscribed under: above every Soul's.
const MARKERS: u64 = 1_000;

impl Served {
    fn start(held: &Held, standing: &[(Id, i64)]) -> Self {
        let mut souls = sitters().to_vec();
        souls.extend(standing.iter().map(|(b, _)| *b));
        let (h, s) = (held.clone(), standing.to_vec());
        Self::start_in(
            seated_world(held, standing),
            move || bodies(&h, &s),
            vec![(held.kind, held.entry.clone())],
            souls,
        )
    }

    /// The world `replica`, its bodies made by `bodies`, its things of `kinds` besides the acts world's own, and a
    /// gateway that follows each of `souls`.
    pub(super) fn start_in(
        replica: Replica,
        bodies: impl Fn() -> Result<Bodies, replica::effects::Refusal> + Send + 'static,
        kinds: Vec<(&'static str, Json)>,
        souls: Vec<Id>,
    ) -> Self {
        Self::start_timed(replica, bodies, kinds, souls, None)
    }

    /// [`Served::start_in`]; with `each`, that many ticks from one act to the next, and the ticks' phases measured.
    pub(super) fn start_timed(
        replica: Replica,
        bodies: impl Fn() -> Result<Bodies, replica::effects::Refusal> + Send + 'static,
        kinds: Vec<(&'static str, Json)>,
        souls: Vec<Id>,
        each: Option<i64>,
    ) -> Self {
        let text = Arc::new(worldd::words::in_memory(LINEAGE).unwrap());
        let mut hub = Hub::with_words(Arc::clone(&text));
        hub.seed(replica.tree());
        let feed = served::start_with(hub).unwrap();
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.measures = each.is_some();
        cfg.tick = Duration::from_millis(50);
        cfg.served = Some(feed.clone());
        cfg.text = Some(text);
        cfg.bodies = Some(Box::new(move |_| bodies()));
        cfg.engine = Some((
            tree_rules(),
            vec![activity(CARRY, ["test:front", "test:back"])],
        ));
        let Json::Obj(mut all) = entries() else {
            unreachable!()
        };
        for (kind, entry) in kinds {
            match all.iter_mut().find(|(k, _)| k == kind) {
                Some((_, own)) => *own = entry,
                None => all.push((kind.to_owned(), entry)),
            }
        }
        let rules = Rules {
            kinds: Json::Obj(all).into(),
            moves: Json::Obj(Vec::new()),
        };
        let world = answers::start(replica, rules, Mem::default(), cfg).unwrap();
        let (ours, gateway) = UnixStream::pair().unwrap();
        gateway
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        std::thread::spawn(move || served::serve(&feed, 1, ours));
        let mut s = Self {
            world,
            gateway,
            souls,
            tick: 1,
            each: each.unwrap_or(100),
            sequence: 0,
            marker: MARKERS,
        };
        for (n, body) in (0..).zip(s.souls.clone()) {
            s.follow(n, body);
        }
        assert!(s.heard().is_empty(), "nobody has spoken");
        s
    }

    fn follow(&mut self, n: u64, body: Id) {
        let request = Value::Map(BTreeMap::from([
            (
                1,
                Value::Array(vec![Value::Map(BTreeMap::from([(2, body.to_value())]))]),
            ),
            (2, Value::Uint(3)),
            (3, Value::Uint(64_000)),
        ]));
        let f = encode(&Value::Map(BTreeMap::from([
            (1, Value::Uint(n)),
            (2, request),
            (3, Value::Array(vec![body.to_value()])),
        ])))
        .unwrap();
        self.gateway
            .write_all(&u32::try_from(f.len()).unwrap().to_be_bytes())
            .unwrap();
        self.gateway.write_all(&f).unwrap();
    }

    /// Who was sent an utterance since the last read, and its words. The tier takes what it is handed in order, so the
    /// grant of one more subscription, the marker, comes after everything the world had it send by then. Each read has a
    /// marker of its own number: a body's subscription is sent its room after its grant, so frames of the last read's
    /// marker are still to come, and would end this read before its line.
    fn heard(&mut self) -> BTreeSet<(Id, String)> {
        self.marker += 1;
        self.follow(self.marker, self.souls[0]);
        let mut out = BTreeSet::new();
        loop {
            let mut len = [0; 4];
            self.gateway.read_exact(&mut len).expect("a frame");
            let mut b = vec![0; u32::from_be_bytes(len) as usize];
            self.gateway.read_exact(&mut b).expect("a frame");
            let Value::Map(m) = decode(&b).unwrap().value else {
                panic!("a frame")
            };
            let (Some(Value::Uint(n)), Some(Value::Bytes(item))) = (m.get(&1), m.get(&2)) else {
                panic!("an item: {m:?}")
            };
            if *n == self.marker {
                let end = encode(&Value::Map(BTreeMap::from([(1, Value::Uint(*n))]))).unwrap();
                self.gateway
                    .write_all(&u32::try_from(end.len()).unwrap().to_be_bytes())
                    .unwrap();
                self.gateway.write_all(&end).unwrap();
                return out;
            }
            if *n > MARKERS {
                continue;
            }
            if let Some(h) = heard(item).unwrap() {
                let words = String::from_utf8(h.words.expect("its words")).unwrap();
                out.insert((self.souls[usize::try_from(*n).unwrap()], words));
            }
        }
    }

    /// `soul` speaks by `verb` (to `to`), and who heard it.
    pub(super) fn speak(&mut self, soul: Id, verb: &str, to: Option<Id>) -> BTreeSet<Id> {
        let words = format!("line {}", self.sequence + 1);
        let p = Value::Map(BTreeMap::from([(
            23,
            Value::Bytes(words.as_bytes().to_vec()),
        )]));
        self.act(soul, verb, to, BTreeMap::from([(1, p)]));
        let heard = self.heard();
        assert!(heard.iter().all(|(_, w)| *w == words), "{heard:?}");
        heard.into_iter().map(|(b, _)| b).collect()
    }

    /// What its ticks took so far, as `health.json` tells it.
    pub(super) fn health(&self) -> Json {
        let m = self.world.measures.as_ref().expect("measured");
        parse(&m.health(worldd::measures::steady_us())).expect("its health")
    }

    /// `soul` does `verb`, which the world takes, and five seconds go by, or what the world was started with
    /// ([`Served::start_timed`]): a line is long over before that Soul says the next.
    pub(super) fn act(
        &mut self,
        soul: Id,
        verb: &str,
        to: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) {
        self.sequence += 1;
        let bytes = intent_bytes(soul, self.sequence, verb, to, parameters);
        let (reply, rx) = channel();
        let tick = self.tick;
        self.tick += self.each;
        self.world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        let (done, ran) = channel();
        self.world
            .events
            .send(answers::Event::RunTo {
                tick: self.tick - 1,
                done,
            })
            .unwrap();
        ran.recv_timeout(Duration::from_secs(60))
            .expect("the clock runs");
        let answer = rx
            .try_iter()
            .find(|f| answers::progress_of(f).is_none())
            .expect("an answer");
        answer_in(&answer)
            .1
            .unwrap_or_else(|why| panic!("{verb}: {why}"));
    }
}

/// Two Souls at either end of a long bench, 6 m apart, and three standing on its line to the west. Each line is heard
/// within its reach of the speaker's own end: a say 5 m, a shout 12 m. Before, both ends were read at the bench's
/// middle: the say reached the other end and missed the Soul 4 m from the speaker, the shout from the east end reached
/// one 12.5 m off, and the one from the west end missed one 11 m off. A whisper goes to the one it names, as it did.
#[test]
fn i9150_a_soul_at_the_end_of_a_long_bench_is_heard_from_there() {
    let bench = long_bench();
    let (west, east) = (w1(), w2());
    let (near, mid, far) = (id(101), id(102), id(103));
    // 4 m, 6.5 m and 11 m west of the west end; 10 m, 12.5 m and 17 m from the east end.
    let standing = [(near, -47_000_000), (mid, -49_500_000), (far, -54_000_000)];
    let mut s = Served::start(&bench, &standing);
    assert_eq!(
        s.speak(west, "test:say", None),
        BTreeSet::from([west, near]),
        "a say from the west end: the Soul 4 m from it, not the one at the other end"
    );
    assert_eq!(
        s.speak(east, "test:shout", None),
        BTreeSet::from([east, west, near]),
        "a shout from the east end stops 12 m from it"
    );
    assert_eq!(
        s.speak(west, "test:shout", None),
        BTreeSet::from([west, east, near, mid, far]),
        "a shout from the west end reaches 12 m from it"
    );
    // A standing Soul's say is measured to where a seated one sits, too.
    assert_eq!(
        s.speak(near, "test:say", None),
        BTreeSet::from([near, mid, west]),
        "a say by the bench: the Soul at the near end"
    );
    assert_eq!(
        s.speak(west, "test:whisper", Some(east)),
        BTreeSet::from([east]),
        "a whisper: the Soul it names, wherever it sits"
    );
}

/// The same rule on a sofa, whose places are half a metre from its origin: a say from its west seat reaches a Soul 4.9 m
/// from that seat and not one 5.3 m from it, though the sofa's origin is nearer the second.
#[test]
fn i9150_a_soul_on_a_sofa_is_heard_from_its_own_seat() {
    let held = the_sofa();
    let seat = held.at.x - 500_000;
    let (hears, misses) = (id(101), id(102));
    let mut s = Served::start(
        &held,
        &[(hears, seat - 4_900_000), (misses, seat + 5_300_000)],
    );
    assert_eq!(
        s.speak(w1(), "test:say", None),
        BTreeSet::from([w1(), w2(), hears])
    );
}

/// A place's point is read once and kept, and read again when its thing is not as it was: a bench a creator made
/// shorter under a seated Soul is measured by the place it has now, never by the one it had.
#[test]
fn i9150_a_place_is_read_again_when_its_thing_changes() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use worldd::views::placed::Placed;
    let world = |lists: Option<u64>| {
        let (_, mut bench) = create(bar(), BAR, ground(), Vec3::ZERO);
        if let Change::Create { fields, .. } = &mut bench {
            fields.extend(lists.map(|west_mm| {
                let row = vec![
                    Value::Uint(1),
                    Value::Nint(west_mm - 1),
                    Value::Uint(450),
                    Value::Uint(0),
                ];
                let slots = Value::Array(vec![Value::Array(row)]);
                (sim::ground::scene::F_SLOTS, slots)
            }));
        }
        let (_, mut seated) = create(w1(), BODY, bar(), Vec3::ZERO);
        if let Change::Create { pose, .. } = &mut seated {
            pose.frame.slot = Some(1);
            pose.support = Support::Slot;
        }
        let floor = create(ground(), OPEN_GROUND, zone_place(), Vec3::ZERO);
        let changes = vec![floor, (ground(), bench), (bar(), seated)];
        world_of(zone_place(), changes)
    };
    let at = |x| Some(Vec3::new(x, 450_000, 0));
    let entries = Arc::new(Json::Null);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let by_entry = move |_: &replica::tree::Tree, _: Id, _: u64| {
        count.fetch_add(1, Ordering::Relaxed);
        let at = Vec3::new(-3_000_000, 450_000, 0);
        Some(sim::setdown::Given { at, stand: at })
    };
    let mut placed = Placed::default();
    let mut read = |r: &Replica, entries: &Arc<Json>| {
        let sat = [w1()].into_iter();
        let all = placed.read(r.tree(), sat, Some(entries), Some(&by_entry), 0);
        assert_eq!(all.len(), 1);
        all[&(bar(), 1)]
    };
    let plain = world(None);
    assert_eq!(read(&plain, &entries), at(-3_000_000));
    assert_eq!(read(&plain, &entries), at(-3_000_000));
    assert_eq!(asked.load(Ordering::Relaxed), 1, "read once and kept");
    assert_eq!(
        read(&plain, &Arc::new(Json::Null)),
        at(-3_000_000),
        "by other entries"
    );
    assert_eq!(asked.load(Ordering::Relaxed), 2, "read again");
    assert_eq!(read(&world(Some(2_500)), &entries), at(-2_500_000));
    assert_eq!(read(&world(Some(2_000)), &entries), at(-2_000_000));
}
