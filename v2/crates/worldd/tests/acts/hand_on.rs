//! #10932: a step of an activity hands a thing on. It is its actor's ordinary give, made to whoever holds the role that
//! says it is handed such a thing: nothing moves before the other's own yes, and the yes, the no, the reach and the free
//! hand are asked as for every give (`sim::activity::offer`). In lockstep, each act arriving at the tick it says.
use super::*;

/// A kitchen: fillers hand dumplings (here the test world's vessels) to the one who boils them.
const KITCHEN: &str = r#"{ "format": "souls-entry/1", "kind": "test:rack", "owner": "thing",
  "links": { "filler": { "n": 1, "from": "body", "most": 3, "audience": { "rule": "everyone" } },
    "boiler": { "n": 2, "from": "body", "most": 1, "audience": { "rule": "everyone" } } },
  "geometry": { "bounds_mm": [300, 100, 300] },
  "state": { "out": { "n": 28, "type": "int", "default": 0, "min": 0, "max": 9, "audience": { "rule": "everyone" } } },
  "roles": { "filler": { "need": "optional", "places": { "in": "here", "within_mm": 3000 } },
    "boiler": { "need": "optional", "places": { "in": "here", "within_mm": 3000 },
      "handed": { "kinds": ["test:vessel"], "by": "filler" } } },
  "forms": {
    "fills": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "link", "link": "filler", "from": "actor", "event": "filler_came" }] },
    "boils": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "link", "link": "boiler", "from": "actor", "event": "boiler_came" }] },
    "stops": { "who": { "link": "filler" }, "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "unlink", "link": "filler", "from": "actor", "event": "filler_left" }] },
    "rests": { "who": { "link": "boiler" }, "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "unlink", "link": "boiler", "from": "actor", "event": "boiler_left" }] },
    "hand_on": { "who": { "link": "filler" }, "starts": "act", "needs": [{ "need": "hand", "holds": "test:vessel" }],
      "steps": [{ "step": "wait", "us": 200000 }],
      "effects": [{ "change": "offer", "what": { "held": "test:vessel" }, "to": { "link": "boiler" },
        "event": "held_out" }] },
    "count_on": { "who": { "link": "filler" }, "starts": "act", "needs": [{ "need": "hand", "holds": "test:vessel" }],
      "steps": [{ "step": "wait", "us": 200000 }],
      "effects": [{ "change": "offer", "what": { "held": "test:vessel" }, "to": { "link": "boiler" },
          "event": "held_out" }, { "change": "set", "field": "out", "by": 1, "event": "counted" }] },
    "drop_in": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "holds": "test:vessel" }], "steps": [],
      "effects": [{ "change": "remove", "what": { "held": "test:vessel" }, "event": "dropped_in" }] } } }"#;

/// A tick of the bodies, µm; `hand_on` waits four of them before it holds its dumpling out.
const TICK: i64 = 50_000;

fn kitchen() -> Id {
    id(40)
}

/// The boiler and three fillers, by their Souls, which are their bodies here.
fn cooks() -> [Id; 4] {
    [w1(), w2(), id(44), id(45)]
}

fn dumplings() -> [Id; 4] {
    [id(50), id(51), id(52), id(53)]
}

/// Where cook `k` stands: two fillers within a metre of the boiler, the third 2.2 m from it.
fn stand(k: usize) -> Vec3 {
    let (dx, dz) = [
        (0, 800_000),
        (-900_000, 800_000),
        (0, 1_700_000),
        (0, -1_400_000),
    ][k];
    Vec3::new(-54_000_000 + dx, 0, 40_000_000 + dz)
}

/// The give, as the world pins it, open for a minute here (`replica/fixtures/activities/give.diag`).
fn give_kind() -> ActivityKind {
    let role = |r: &str| {
        let voice = Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, Value::Uint(4))]));
        Value::Map(BTreeMap::from([
            (1, Value::Text(name(r))),
            (2, Value::Text(name("souls:here"))),
            (3, Value::Array(vec![voice])),
        ]))
    };
    let hash = "0".repeat(63) + "9";
    ActivityKind::from_value(&Value::Map(BTreeMap::from([
        (1, Value::Text(name(&format!("souls:give@1220{hash}")))),
        (2, Value::Uint(1)),
        (
            3,
            Value::Array(vec![role("souls:giver"), role("souls:taker")]),
        ),
        (4, Value::Uint(60_000_000)),
        (5, Value::Uint(400_000)),
    ])))
    .expect("the give")
}

/// The world as built: each filler holds a dumpling in its first hand, and the boiler one in each of its first `full`.
fn built_with(full: u64) -> Replica {
    built_as(full, &BTreeMap::new())
}

/// [`built_with`], each thing held in the state `state`.
fn built_as(full: u64, state: &BTreeMap<u64, Value>) -> Replica {
    let g = ground();
    let mut all = built();
    all.extend((2..4).map(|k| create(cooks()[k], WALKER, g, stand(k))));
    for (_, c) in &mut all {
        if let Change::Create { node, pose, .. } = c
            && let Some(k) = cooks().iter().position(|who| who == node)
        {
            pose.position = stand(k);
        }
    }
    let middle = Vec3::new(-54_000_000, 0, 40_000_000);
    all.push(create(kitchen(), RACK, g, middle));
    let theirs = (1..4).map(|k| (dumplings()[k], cooks()[k], 1));
    let its = (0..full).map(|h| (id(60 + h), cooks()[0], 1 + h));
    for (thing, who, hand) in theirs.chain(its) {
        let (on, mut change) = create(thing, VESSEL, who, Vec3::ZERO);
        if let Change::Create { pose, fields, .. } = &mut change {
            fields.clone_from(state);
            pose.frame.slot = Some(hand);
            pose.support = Support::Slot;
        }
        all.push((on, change));
    }
    world_of(zone_place(), all)
}

type Params = BTreeMap<u64, Value>;

/// #11939: content's guitar, read as written, as what the fillers hold.
const GUITAR: &str = include_str!("../../../../../content/kinds/music/guitar.json");

/// How long a Soul's client is away before it is gone, µm.
const GONE: replica::time::Micros = 1_000_000;

struct Shift {
    /// The fillers hold guitars, not dumplings.
    guitars: bool,
    run: Run,
    made: Replica,
    sequence: BTreeMap<Id, u64>,
    replies: Vec<std::sync::mpsc::Receiver<Vec<u8>>>,
    tick: i64,
}

impl Shift {
    /// A shift in a world on `store`, everybody in their role by tick 10.
    fn new(full: u64) -> Shift {
        Shift::of(built_with(full), false)
    }

    /// [`Shift::new`] on the world `made`, the fillers' things guitars if `guitars`.
    fn of(made: Replica, guitars: bool) -> Shift {
        let mut s = Shift::on(made, Mem::with(Vec::new()), guitars);
        s.ask(1, 0, "test:boils", kitchen());
        for k in 1..4 {
            s.ask(1, k, "test:fills", kitchen());
        }
        s.to(10);
        assert_eq!(s.said(), vec![Ok(()); 4], "everybody has a role");
        s
    }

    fn on(made: Replica, store: Mem, guitars: bool) -> Shift {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| {
            let (town, g) = town();
            let frame = Frame {
                node: g,
                slot: None,
            };
            let place =
                |k: usize| town.surfaces[&g].place(cooks()[k], frame, stand(k), Quat::IDENTITY);
            let more = [place(2)?, place(3)?];
            let mut b = bodies_on(town, g, [(g, stand(0)), (g, stand(1))])?;
            for p in more {
                b.add_body(humanoid(), p)?;
            }
            Ok(b)
        }));
        let mut rules = tree_rules();
        rules.souls.extend(cooks());
        cfg.engine = Some((rules, vec![give_kind()]));
        if guitars {
            cfg.gone_after = GONE;
        }
        let Json::Obj(mut all) = entries() else {
            unreachable!("the entries")
        };
        all.retain(|(kind, _)| kind != RACK && !(guitars && kind == VESSEL));
        if guitars {
            let guitar = GUITAR.replace("\"eden:guitar\"", "\"test:vessel\"");
            all.push((VESSEL.into(), parse(&guitar).unwrap()));
        }
        all.push((RACK.into(), parse(KITCHEN).unwrap()));
        let kinds = Rules {
            kinds: Json::Obj(all).into(),
            moves: Json::Obj(Vec::new()),
        };
        let world = answers::start(made.frozen(), kinds, store.clone(), cfg).expect("it starts");
        Shift {
            guitars,
            run: Run {
                world,
                store,
                path: std::path::PathBuf::new(),
            },
            made,
            sequence: BTreeMap::new(),
            replies: Vec::new(),
            tick: 0,
        }
    }

    /// Cook `k` asks `verb` of `target`, arriving at `tick`.
    fn ask(&mut self, tick: i64, k: usize, verb: &str, target: Id) {
        self.ask_with(tick, k, verb, target, BTreeMap::new());
    }

    /// The same, with `params`.
    fn ask_with(&mut self, tick: i64, k: usize, verb: &str, target: Id, params: Params) {
        let who = cooks()[k];
        let sequence = self.sequence.entry(who).or_default();
        *sequence += 1;
        let bytes = intent_bytes(who, *sequence, verb, Some(target), params);
        let (reply, rx) = std::sync::mpsc::channel();
        let sent = answers::Event::ArrivalAt { tick, bytes, reply };
        self.run.world.events.send(sent).unwrap();
        self.replies.push(rx);
    }

    fn to(&mut self, tick: i64) {
        let (done, ran) = std::sync::mpsc::channel();
        let to = answers::Event::RunTo { tick, done };
        self.run.world.events.send(to).unwrap();
        ran.recv().unwrap();
        self.tick = tick;
    }

    /// The one end of each act asked since the last call, in order: done, or its refusal's name.
    fn said(&mut self) -> Vec<Result<(), String>> {
        let last = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| {
            let mut ends = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
            let end = ends.next().expect("an answer");
            assert!(ends.next().is_none(), "one answer");
            answer_in(&end).1.map(|_| ())
        };
        std::mem::take(&mut self.replies).iter().map(last).collect()
    }

    /// Acts `verb` of cook `k` at `target` now, and runs until it is answered.
    fn does(&mut self, k: usize, verb: &str, target: Id) -> Result<(), String> {
        self.ask(self.tick + 1, k, verb, target);
        self.to(self.tick + 10);
        self.said().remove(0)
    }

    /// Every give offered so far: its offer, the giver, those asked, the thing.
    fn offers(&self) -> Vec<(Id, Id, Vec<Id>, Id)> {
        let read = |v: &Value| replica::effects::read_id(v).unwrap();
        let of = |f: BTreeMap<u64, Value>| {
            let Value::Array(asked) = &f[&3] else {
                panic!("who is asked")
            };
            let asked = asked.iter().map(read).collect();
            (read(&f[&1]), read(&f[&5]), asked, read(&f[&6]))
        };
        said(&self.run, replica::activity::OFFER)
            .into_iter()
            .map(of)
            .collect()
    }

    /// Whose hand `thing` is in, when it is in one; none when it is no more.
    fn holder(&self, thing: Id) -> Option<Id> {
        let now = self.run.replay_on(self.made.frozen());
        let t = now.tree();
        let n = t.node(t.handle(thing)?)?;
        n.slot().and(n.parent())
    }

    /// Stopped and started again on its log.
    fn again(self) -> Shift {
        let (store, made) = (self.run.store.clone(), self.made.frozen());
        self.run.world.stop();
        let mut next = Shift::on(made, store, self.guitars);
        next.sequence = self.sequence;
        // World time goes on where the log ends, at the latest here.
        next.tick = self.tick;
        next
    }

    fn over(self) -> Vec<u8> {
        let log = self.run.store.0.lock().unwrap().bytes.clone();
        self.run.world.stop();
        log
    }
}

/// The step holds the dumpling out, and nothing more: it is the filler's until the boiler's own yes, which a give's
/// answer is. A second yes finds no offer. The act's one answer is its own.
#[test]
fn i10932_what_a_step_holds_out_is_the_others_only_with_its_own_yes() {
    let mut s = Shift::new(0);
    let [boiler, filler, ..] = cooks();
    let dumpling = dumplings()[1];
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let [(offer, giver, asked, thing)] = &s.offers()[..] else {
        panic!("one offer: {:?}", s.offers())
    };
    assert_eq!((*giver, *thing), (filler, dumpling));
    assert_eq!(asked, &[boiler], "the one who holds the role it names");
    let offer = *offer;
    assert_eq!(
        s.holder(dumpling),
        Some(filler),
        "nothing moves before the yes"
    );
    s.to(s.tick + 100);
    assert_eq!(s.holder(dumpling), Some(filler), "nor five seconds on");
    assert_eq!(s.does(0, "activity:accept", offer), Ok(()));
    assert_eq!(s.holder(dumpling), Some(boiler));
    assert_eq!(
        s.does(0, "activity:accept", offer),
        Err("thing-missing".to_owned()),
        "a yes sent twice: the offer is no more"
    );
    assert_eq!(s.holder(dumpling), Some(boiler));
    s.over();
}

/// A no, and a give nobody answers, leave the thing where it is; for a minute after, the same act of that filler's is done
/// and asks the boiler nothing, while another filler's does.
#[test]
fn i10932_a_no_leaves_it_with_the_giver_and_the_step_does_not_ask_again_at_once() {
    let mut s = Shift::new(0);
    let [boiler, filler, other, _] = cooks();
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let offer = s.offers()[0].0;
    assert_eq!(s.does(0, "activity:decline", offer), Ok(()));
    assert_eq!(s.holder(dumplings()[1]), Some(filler));
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()), "done");
    assert_eq!(s.offers().len(), 1, "and nobody asked");
    assert_eq!(s.does(2, "test:hand_on", kitchen()), Ok(()));
    assert_eq!(s.offers()[1..].len(), 1, "another filler asks");
    assert_eq!(s.offers()[1].1, other);
    // Nobody answers that one: it lapses after the give's own time (a minute here).
    let minute = 60_000_000 / TICK;
    s.to(s.tick + minute + 5);
    let lapsed = said(&s.run, replica::activity::OFFER_LAPSED);
    assert_eq!(lapsed.len(), 1, "{lapsed:?}");
    assert_eq!(s.holder(dumplings()[2]), Some(other));
    // A minute after the no the first may ask again.
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    assert_eq!(s.offers().len(), 3);
    assert_eq!(s.offers()[2].2, [boiler]);
    s.over();
}

/// The yes is refused as every give's is: with the taker's hands full, with the giver out of reach, and once the giver no
/// longer holds the thing. The thing stays where it is, and the offer open.
#[test]
fn i10932_the_yes_is_refused_as_every_gives_is() {
    let mut s = Shift::new(2);
    let [boiler, filler, _, far] = cooks();
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    assert_eq!(s.does(3, "test:hand_on", kitchen()), Ok(()));
    let (near, beyond) = (s.offers()[0].0, s.offers()[1].0);
    let yes = |s: &mut Shift, offer: Id| s.does(0, "activity:accept", offer);
    assert_eq!(yes(&mut s, near), Err("give.no-free-hand".to_owned()));
    assert_eq!(s.holder(dumplings()[1]), Some(filler));
    assert_eq!(s.does(0, "test:drop_in", kitchen()), Ok(()));
    assert_eq!(yes(&mut s, beyond), Err("give.too-far".to_owned()));
    assert_eq!(s.holder(dumplings()[3]), Some(far));
    // The same offer, its hands free now.
    assert_eq!(yes(&mut s, near), Ok(()));
    assert_eq!(s.holder(dumplings()[1]), Some(boiler));

    assert_eq!(s.does(2, "test:hand_on", kitchen()), Ok(()));
    let gone = s.offers()[2].0;
    assert_eq!(s.does(2, "test:drop_in", kitchen()), Ok(()));
    let said = yes(&mut s, gone);
    println!("a yes once the thing is no more: {said:?}");
    assert!(said.is_err());
    assert_eq!(s.holder(dumplings()[2]), None, "it is not made again");
    s.over();
}

/// Two fillers at one table hold theirs out in one tick, and one of them leaves the kitchen in the very tick of the yes to both. Each
/// dumpling is in one hand all along: the other filler's goes to the boiler, and the leaver's is where its yes was
/// answered to put it. Played twice, the world asks in the same order and answers the same.
#[test]
fn i10932_offers_of_one_tick_come_in_one_order_and_a_leave_in_that_tick_loses_nothing() {
    let play = || {
        let mut s = Shift::new(0);
        let [boiler, first, second, _] = cooks();
        s.ask(20, 2, "test:hand_on", kitchen());
        s.ask(20, 1, "test:hand_on", kitchen());
        // Where the steps' waits end: the first lands within a tick or two of 24.
        s.to(23);
        let held = [1, 2].map(|k| s.holder(dumplings()[k]));
        assert_eq!(held, [Some(first), Some(second)]);
        s.to(40);
        assert_eq!(s.said(), [Ok(()), Ok(())]);
        let offers = s.offers();
        assert_eq!(offers.len(), 2);
        s.ask(41, 1, "test:stops", kitchen());
        s.ask(41, 0, "activity:accept", offers[0].0);
        s.ask(41, 0, "activity:accept", offers[1].0);
        s.to(50);
        let said = s.said();
        println!("a leave and two yeses in one tick: {said:?}");
        assert_eq!(said[0], Ok(()), "a leave is always taken");
        let givers = [(1, first), (2, second)];
        for (offer, yes) in offers.iter().zip(&said[1..]) {
            let (_, giver) = *givers.iter().find(|(_, g)| *g == offer.1).unwrap();
            let now = match yes {
                Ok(()) => boiler,
                Err(why) => {
                    assert_eq!((why.as_str(), giver), ("offer-withdrawn", first));
                    giver
                }
            };
            assert_eq!(s.holder(offer.3), Some(now), "in one hand");
        }
        let order: Vec<(Id, Id)> = offers.iter().map(|o| (o.1, o.3)).collect();
        s.over();
        (order, said)
    };
    let (one, two) = (play(), play());
    println!("in this order: {one:?}");
    assert_eq!(one, two);
}

/// A filler that leaves the kitchen in any tick of its act, before it holds its dumpling out, as it does and after: the
/// dumpling is its own all along, and a yes that comes after the leave is refused, for the offer is over.
#[test]
fn i10932_a_giver_that_leaves_keeps_what_it_held_out() {
    for leaves in 20..28 {
        let mut s = Shift::new(0);
        let [boiler, filler, ..] = cooks();
        s.ask(20, 1, "test:hand_on", kitchen());
        s.ask(leaves, 1, "test:stops", kitchen());
        s.to(40);
        let (said, offers) = (s.said(), s.offers());
        println!("left at tick {leaves}: {said:?}, offers {}", offers.len());
        assert_eq!(said[1], Ok(()), "a leave is always taken");
        assert_eq!(s.holder(dumplings()[1]), Some(filler));
        assert!(offers.len() <= 1);
        if let Some(offer) = offers.first() {
            assert_eq!(said[0], Ok(()), "what was held out was done");
            assert_eq!(offer.2, [boiler]);
            let late = s.does(0, "activity:accept", offer.0);
            assert_eq!(late, Err("offer-withdrawn".to_owned()));
            assert_eq!(s.holder(dumplings()[1]), Some(filler));
        }
        s.over();
    }
}

/// The boiler leaves its place between the offer and its yes: the offer was to whoever boils, so it is over. Back in its
/// place it is asked anew, and what it was handed goes with it when it leaves again.
#[test]
fn i10932_a_taker_that_leaves_is_handed_nothing_and_keeps_what_it_was_handed_before() {
    let mut s = Shift::new(0);
    let [boiler, filler, other, _] = cooks();
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let offer = s.offers()[0].0;
    assert_eq!(s.does(0, "test:rests", kitchen()), Ok(()));
    let late = s.does(0, "activity:accept", offer);
    assert_eq!(late, Err("offer-withdrawn".to_owned()));
    assert_eq!(s.holder(dumplings()[1]), Some(filler));
    let nobody = s.does(2, "test:hand_on", kitchen());
    assert_eq!(nobody, Err("offer-to-nobody".to_owned()));
    assert_eq!(s.does(0, "test:boils", kitchen()), Ok(()));
    assert_eq!(s.does(2, "test:hand_on", kitchen()), Ok(()));
    let next = s.offers()[1].0;
    assert_eq!(s.does(0, "activity:accept", next), Ok(()));
    assert_eq!(s.does(0, "test:rests", kitchen()), Ok(()));
    assert_eq!(s.holder(dumplings()[2]), Some(boiler), "it is its own now");
    assert_ne!(s.holder(dumplings()[2]), Some(other));
    s.over();
}

/// The world started again between the offer and the yes: the dumpling is the filler's, once, and is held out again.
#[test]
fn i10932_a_restart_between_the_offer_and_the_yes_neither_loses_nor_doubles_it() {
    let mut s = Shift::new(0);
    let [boiler, filler, ..] = cooks();
    let dumpling = dumplings()[1];
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let before = s.offers()[0].0;
    let mut s = s.again();
    assert_eq!(s.holder(dumpling), Some(filler));
    let late = s.does(0, "activity:accept", before);
    assert_eq!(late, Err("thing-missing".to_owned()), "no offer lives on");
    assert_eq!(s.holder(dumpling), Some(filler), "the giver's still");
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let offers = s.offers();
    assert_eq!(offers.len(), 2, "it is held out again");
    assert_eq!(s.does(0, "activity:accept", offers[1].0), Ok(()));
    assert_eq!(s.holder(dumpling), Some(boiler));
    s.over();
}

/// One dumpling, two givers: while the first filler's act holds it out, the dumpling goes to the second by a give between
/// the two, in every tick of it, and the second holds it out as well. Whoever holds it is its one giver: of the yeses to
/// all that was offered one counts, and the dumpling is in one hand after each.
#[test]
fn i10932_a_thing_that_changes_hands_meanwhile_has_one_giver() {
    let mut twice = 0;
    for after in 0..8 {
        let mut s = Shift::new(0);
        let [boiler, first, second, _] = cooks();
        let dumpling = dumplings()[1];
        assert_eq!(s.does(2, "test:drop_in", kitchen()), Ok(()));
        let kind = give_kind().name;
        let given = BTreeMap::from([
            (1, Value::Text(kind)),
            (2, Value::Text(name("souls:giver"))),
            (3, Value::Array(vec![second.to_value()])),
            (4, dumpling.to_value()),
        ]);
        s.ask_with(s.tick + 1, 1, "activity:offer", ground(), given);
        s.to(s.tick + 5);
        assert_eq!(s.said(), [Ok(())]);
        let between = s.offers()[0].0;
        let t = s.tick + 1;
        s.ask(t, 1, "test:hand_on", kitchen());
        s.ask(t + after, 2, "activity:accept", between);
        s.ask(t + after + 1, 2, "test:hand_on", kitchen());
        s.to(t + 30);
        let said = s.said();
        let held_out: Vec<_> = s.offers().split_off(1);
        println!("given on {after} ticks later: {said:?}, offers {held_out:?}");
        assert_eq!(said[1], Ok(()), "the give between the two");
        assert_eq!(said[2], Ok(()), "whoever has it now holds it out");
        assert_eq!(s.holder(dumpling), Some(second));
        twice += usize::from(held_out.len() == 2);
        let yeses: Vec<_> = (held_out.iter())
            .map(|(offer, giver, asked, thing)| {
                assert_eq!((&asked[..], *thing), (&[boiler][..], dumpling));
                let yes = s.does(0, "activity:accept", *offer);
                let now = if yes.is_ok() { boiler } else { second };
                assert_eq!(s.holder(dumpling), Some(now), "in one hand");
                (*giver, yes)
            })
            .collect();
        for (giver, yes) in yeses {
            match giver == second {
                true => assert_eq!(yes, Ok(())),
                false => assert_eq!((giver, yes), (first, Err("give.not-held".to_owned()))),
            }
        }
        s.over();
    }
    assert!(twice > 0, "in some tick both had held it out");
}

/// An act that hands on and also changes its thing holds the thing as any act with an effect does: a second one is refused
/// meanwhile. An act that only hands on neither waits for it nor keeps it waiting.
#[test]
fn i10932_an_act_that_also_changes_the_thing_holds_it_as_before() {
    let ask = |one: &str, other: &str| {
        let mut s = Shift::new(0);
        s.ask(20, 1, one, kitchen());
        s.ask(21, 2, other, kitchen());
        s.to(40);
        let (said, offers) = (s.said(), s.offers().len());
        s.over();
        println!("{one}, then {other}: {said:?}, offers {offers}");
        (said, offers)
    };
    let held = Err("thing-reserved".to_owned());
    assert_eq!(
        ask("test:count_on", "test:count_on"),
        (vec![Ok(()), held], 1)
    );
    let both = (vec![Ok(()), Ok(())], 2);
    assert_eq!(ask("test:count_on", "test:hand_on"), both);
    assert_eq!(ask("test:hand_on", "test:count_on"), both);
}

/// Who plays guitar `thing`, and what is heard of it (`silent` when never set).
fn heard(s: &Shift, thing: Id) -> (Vec<Id>, String) {
    let now = s.run.replay_on(s.made.frozen());
    let t = now.tree();
    let players = (t.links_at(thing).iter())
        .filter(|e| t.ty(e).as_str().ends_with(":player"))
        .map(|e| e.other)
        .collect();
    let n = t.node(t.handle(thing).unwrap()).unwrap();
    let music = match n.fields().get(&28) {
        Some(Value::Text(v)) => v.as_str().rsplit(':').next().unwrap().to_owned(),
        None => "silent".to_owned(),
        other => panic!("music {other:?}"),
    };
    (players, music)
}

fn silent() -> (Vec<Id>, String) {
    (Vec::new(), "silent".to_owned())
}

/// A shift whose first filler plays its guitar.
fn plays() -> Shift {
    let mut s = Shift::of(built_with(0), true);
    let thing = dumplings()[1];
    assert_eq!(s.does(1, "test:play", thing), Ok(()));
    s.to(s.tick + 40);
    let on = (vec![cooks()[1]], "calm".to_owned());
    assert_eq!(heard(&s, thing), on, "it plays on while it is held");
    s
}

/// Puts guitar `thing` of cook `k` down where it stands.
fn sets_down(s: &mut Shift, k: usize, thing: Id) {
    let here = BTreeMap::from([(1, Value::Text(name("place:here")))]);
    s.ask_with(s.tick + 1, k, "hands:set-down", thing, here);
    s.to(s.tick + 100);
    assert_eq!(s.said(), [Ok(())]);
    assert_eq!(s.holder(thing), None, "it is down");
}

/// #11939: a guitar put down at its player's own feet, who stands on there, is silent and nobody's; whoever takes it
/// next plays it at once.
#[test]
fn i11939_what_was_played_in_the_hand_is_silent_once_it_is_set_down() {
    let mut s = plays();
    let guitar = dumplings()[1];
    let no = s.does(1, "test:play_happy", guitar);
    println!("while it plays: {no:?}");
    no.expect_err("it stops first");
    sets_down(&mut s, 1, guitar);
    assert_eq!(heard(&s, guitar), silent());
    let told = said(&s.run, "souls:activity-ended");
    let whys: Vec<_> = told.iter().filter_map(|f| f.get(&2)).collect();
    let why = Value::Text(name("souls:out-of-reach"));
    assert_eq!(whys, [&why], "why it stopped, once");
    s.ask(s.tick + 1, 0, "test:take", guitar);
    s.to(s.tick + 100);
    assert_eq!(s.said(), [Ok(())]);
    assert_eq!(s.does(0, "test:play_sad", guitar), Ok(()));
    assert_eq!(heard(&s, guitar), (vec![cooks()[0]], "sad".to_owned()));
    assert_eq!(s.does(0, "test:stop", guitar), Ok(()));
    assert_eq!(heard(&s, guitar), silent(), "its own stop, as before");
    s.over();
}

/// #11939: handed to the next while it sounds, it is silent in the other's hand, who plays it at once.
#[test]
fn i11939_what_was_played_in_the_hand_is_silent_once_it_is_handed_over() {
    let mut s = plays();
    let guitar = dumplings()[1];
    assert_eq!(s.does(1, "test:hand_on", kitchen()), Ok(()));
    let offer = s.offers()[0].0;
    assert_eq!(heard(&s, guitar).1, "calm", "held out, still its player's");
    assert_eq!(s.does(0, "activity:accept", offer), Ok(()));
    assert_eq!(s.holder(guitar), Some(cooks()[0]));
    assert_eq!(heard(&s, guitar), silent());
    assert_eq!(s.does(0, "test:play_happy", guitar), Ok(()));
    assert_eq!(heard(&s, guitar), (vec![cooks()[0]], "happy".to_owned()));
    s.over();
}

/// #11939: its player's client is away for good, the guitar still in its hand: silent. For a moment changes nothing.
#[test]
fn i11939_what_was_played_in_the_hand_is_silent_once_its_player_is_away() {
    let mut s = plays();
    let guitar = dumplings()[1];
    let tell = |s: &Shift, here: bool, whole: bool| {
        let rows = cooks().map(|who| (who, here || who != cooks()[1])).to_vec();
        let presence = answers::Event::Presence(1, rows, whole);
        s.run.world.events.send(presence).unwrap();
    };
    let gone = GONE / TICK;
    tell(&s, true, true);
    s.to(s.tick + 2);
    tell(&s, false, false);
    s.to(s.tick + gone / 2);
    tell(&s, true, false);
    s.to(s.tick + 2 * gone);
    assert_eq!(heard(&s, guitar).1, "calm", "away for a moment");
    tell(&s, false, false);
    s.to(s.tick + gone + 20);
    assert_eq!(heard(&s, guitar), silent());
    s.over();
}

/// #11939: a world started again while it is played plays on, and it is silent once set down as before.
#[test]
fn i11939_a_restart_while_it_is_played_in_the_hand_changes_nothing() {
    let mut s = plays().again();
    let guitar = dumplings()[1];
    s.to(s.tick + 40);
    let on = (vec![cooks()[1]], "calm".to_owned());
    assert_eq!(heard(&s, guitar), on, "still in its hand, still played");
    sets_down(&mut s, 1, guitar);
    assert_eq!(heard(&s, guitar), silent());
    s.over();
}

/// #11939: one that an engine before this left sounding with nobody at it is played by whoever holds it, without a
/// `stop` nobody could give.
#[test]
fn i11939_one_left_sounding_by_nobody_is_played_at_once() {
    let guitar = dumplings()[1];
    let calm = BTreeMap::from([(28, Value::Text(name("test:calm")))]);
    let mut s = Shift::of(built_as(0, &calm), true);
    assert_eq!(heard(&s, guitar), (Vec::new(), "calm".to_owned()));
    assert_eq!(s.does(1, "test:play_sad", guitar), Ok(()));
    assert_eq!(heard(&s, guitar), (vec![cooks()[1]], "sad".to_owned()));
    assert_eq!(s.does(1, "test:stop", guitar), Ok(()));
    assert_eq!(heard(&s, guitar), silent());
    s.over();
}
