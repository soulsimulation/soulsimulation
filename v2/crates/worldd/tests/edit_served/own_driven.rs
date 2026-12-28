//! #11169, served: a boat and a cart whose kinds a creator defined in the running world go as the library's do. The boat
//! is rowed out and back, also through a restart under way, and one that lies on no course is given its own by the next
//! start. The cart drives round what stands in its way, is told where there is no room for its size, and stands where it
//! was driven to after a restart. A chair on castors, which its kind doesn't say is driven, goes nowhere and says why.

use super::*;
use replica::kinds::defined;

/// A boat of the creator's own: whoever is at the oars rows it, one more rides along.
const SKIFF: &str = r#"{"format":"souls-entry/1","kind":"yard:skiff","owner":"thing",
  "points":{"bank":{"role":"stand","at_mm":[0,0,2200],"yaw_mdeg":180000},"grips":{"role":"contact","at_mm":[0,600,-100]}},
  "slots":{"oars":{"admits":"body","posture":"sit","most":1,"at_mm":[0,390,100],"yaw_mdeg":180000,"stand":"bank","board_mm":4000},
    "stern":{"admits":"body","posture":"sit","most":1,"at_mm":[0,390,-700],"stand":"bank","board_mm":4000}},
  "geometry":{"bounds_mm":[1500,700,3400],"solids_mm":[[0,0,700,1700,0,0,500]]},
  "forms":{"ride":{"who":"anyone","starts":"act","needs":[{"need":"slot_free","slot":"oars"}],
      "steps":[{"step":"walk_to","point":"oars"},{"step":"sit","slot":"oars"}],
      "effects":[{"change":"reparent","what":"actor","into":"oars","event":"took_the_oars"}]},
    "steer":{"who":"holder","starts":"act","needs":[],"steps":[{"step":"move","move":"steer","at":"grips"}],"effects":[]}},
  "vehicle":{"drive":"oars","steer":"steer","speed_mm_s":1500,"ground":"deep_water"}}"#;

/// A cart of the creator's own with one seat. `{vehicle}` is how it is driven, or nothing: then it's a chair on castors.
const CART: &str = r#"{"format":"souls-entry/1","kind":"yard:NAME","owner":"thing",
  "points":{"side":{"role":"stand","at_mm":[-850,0,-200],"yaw_mdeg":90000},"wheel":{"role":"contact","at_mm":[0,800,250]}},
  "slots":{"driver":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,-200],"stand":"side"}},
  "geometry":{"bounds_mm":[1000,900,1600],"solids_mm":[[0,0,500,800,0,0,900]]},"motion":{"how":"wheeled"},
  "forms":{"ride":{"who":"anyone","starts":"act","needs":[{"need":"slot_free","slot":"driver"}],
      "steps":[{"step":"walk_to","point":"driver"},{"step":"sit","slot":"driver"}],
      "effects":[{"change":"reparent","what":"actor","into":"driver","event":"got_in"}]},
    "steer":{"who":"holder","starts":"act","needs":[],"steps":[{"step":"move","move":"steer","at":"wheel"}],"effects":[]}}VEHICLE}"#;
const DRIVEN: &str = r#","vehicle":{"drive":"driver","steer":"steer","speed_mm_s":3000,"turn_mm":1500,"ground":"level"}"#;

/// Four walls 10 m long with one gap 700 mm wide in the south: a body goes through it, the cart doesn't.
const FOLD: &str = r#"{"format":"souls-entry/1","kind":"yard:fold","owner":"thing",
  "geometry":{"bounds_mm":[10000,1500,10000],"solids_mm":[[0,4900,5000,100,0,0,1500],[-4900,0,100,5000,0,0,1500],
    [4900,0,100,5000,0,0,1500],[-2675,-4900,2325,100,0,0,1500],[2675,-4900,2325,100,0,0,1500]]}}"#;

/// Where the cart stands, where the fold does, and where the cart is driven: behind the fold, seen from it, mm.
const STANDS: [i64; 2] = [-12_000, -106_000];
const FOLDED: [i64; 2] = [-12_000, -92_000];
const BEHIND: [i64; 2] = [-12_000, -82_000];
const CHAIR: [i64; 2] = [-20_000, -106_000];

fn cart(name: &str, vehicle: &str) -> String {
    CART.replace("NAME", name).replace("VEHICLE", vehicle)
}

impl Shore {
    /// The creator defines `entry` in the running world and puts one down: its id.
    pub(super) fn makes(&self, seq: u64, entry: &str, at: [i64; 2]) -> Id {
        let made = defined::read(entry.as_bytes(), &|_| false).expect("a creator's kind");
        self.edit(
            seq,
            Op::Place {
                name: 1,
                kind: Name::new(&defined::kind().0).unwrap(),
                parent: Ref::Node(self.w.root),
                at: Spot {
                    support: Support::None,
                    ..self.spot([0; 2])
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(entry.into()))]),
            },
        );
        self.edit(
            seq + 20,
            Op::Place {
                name: 1,
                kind: Name::new(&made.full).unwrap(),
                parent: Ref::Node(self.w.ground),
                at: self.spot(at),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            },
        );
        self.of(replica::world_model::plain(&made.full))
            .expect("it was put down")
    }

    /// What the first Soul is told when it steers `boat` to `to`, mm, with one more like it at `at` that is kept to the
    /// second. The change is put to a copy of the world: this one declares no audience an edit could name.
    fn shut_by_kept(&self, boat: Id, to: [i64; 2], at: [i64; 2]) -> String {
        use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
        let um = |[x, z]: [i64; 2]| [x * 1_000, z * 1_000];
        let (copy, rules) = served_copy(&self.w);
        let mut tree = copy.tree().frozen();
        let (kind, mut place, mut fields) = {
            let n = tree.node(tree.handle(boat).unwrap()).unwrap();
            (n.kind().clone(), n.place().unwrap(), n.fields().clone())
        };
        let here = place.position;
        [place.position.x, place.position.z] = um(at);
        // Moored where it lies, with its hull, as the boat it is like: one with no mooring is no boat on the water.
        let course = fields.get_mut(&replica::schedule::F_COURSE).unwrap();
        let mut moored = replica::schedule::course::Course::read(course).unwrap();
        for s in &mut moored.stations {
            s.at = s.at.plus(place.position.minus(here).unwrap()).unwrap();
        }
        *course = moored.to_value();
        let audience = Audience::Of(self.w.souls[1]);
        let pose = replica::pose::Pose {
            frame: replica::pose::Frame {
                node: self.w.ground,
                slot: None,
            },
            position: place.position,
            orientation: place.orientation,
            support: place.support,
        };
        let change = Change::Create {
            node: Id::new(Scope([0x5e; 16]), 1).unwrap(),
            kind,
            pose,
            audience,
            fields,
        };
        let made = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience,
                node: self.w.ground,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let hash = copy.header().hash().to_bytes();
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(hash)),
            (2, Value::Array(vec![made.to_value()])),
        ]));
        let part = Part::read(&encode(&part).unwrap()).unwrap();
        tree.apply(copy.header(), &part).unwrap();
        let doors = sim::links::Doors::new(copy.header().clone(), rules, tree.next());
        let town = sim::walk::town::Town::new(tree.frozen(), self.w.ground, doors).unwrap();
        let waters = sim::courses::punts::waters_of(&tree, self.w.ground).unwrap();
        let entries = json::Value::Obj(seeded_entries(&self.w));
        let about = worldd::hulls::About {
            entries: &entries,
            town: &town,
        };
        let (on, way) = ((boat, self.w.ground), (here, um(to)));
        let got = worldd::hulls::way(&tree, about, self.w.souls[0], on, &waters, way, 0);
        let why = got.expect_err("it lies there").expect("and says why");
        format!("{} {}", why.name, why.detail)
    }

    /// Where `thing` stands, mm, when it is not on its way.
    fn stands(&self, thing: Id) -> Option<[i64; 2]> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let n = t.node(t.handle(thing)?)?;
        let at = n.place()?.position;
        let goes = worldd::engine::driven::order_of(n.fields()).is_some();
        (!goes).then_some([at.x / 1_000, at.z / 1_000])
    }

    /// Runs the world until `thing` stands within half a metre of `to`, 2 min at most.
    fn comes_to(&self, thing: Id, to: [i64; 2]) {
        let from = world_tick(&self.w);
        loop {
            let at = self.stands(thing);
            if at.is_some_and(|[x, z]| (x - to[0]).abs().max((z - to[1]).abs()) < 500) {
                return;
            }
            assert!(
                world_since(&self.w, from) < Duration::from_secs(120),
                "{to:?}: {at:?}"
            );
            pass(&self.w, Duration::from_millis(500));
        }
    }
}

#[test]
fn a_boat_of_a_creators_own_kind_is_rowed() {
    let y = seeded("own-boat");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.makes(1, SKIFF, MOORED);
    let [x, up, z] = y.at(boat);
    assert_eq!(
        [x, up, z],
        [MOORED[0], 150, MOORED[1]],
        "moored on the water"
    );
    y.rows(&mut ada, boat, MOORED, OUT);

    // Its creator moves it to the other water. The world is stopped while she is on her way out there: she comes to where
    // she was going, back to that berth and never to the first one, and gets off.
    let node = Ref::Node(boat);
    let at = y.spot(THERE);
    y.edit(60, Op::Move { node, at });
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "into it: {got:?}");
    let got = steer(&mut ada, boat, FAR);
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    y.until(boat, THERE, false);
    drop((ada, server));
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    let [x, _, z] = y.at(boat);
    assert!(
        (FAR[0]..=THERE[0]).contains(&x),
        "between the two: {x}, {z}"
    );
    y.until(boat, FAR, true);
    let got = ada.act("carrier:land", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "back: {got:?}");
    y.until(boat, THERE, true);
    pass(&y.w, Duration::from_secs(3));
    y.gets_off(&mut ada, boat);

    // One that is on no course is given its own by the next start.
    drop((ada, server));
    plant(&y.w, &[boat], F_COURSE, Value::Map(BTreeMap::new()));
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 2_000;
    y.rows(&mut ada, boat, THERE, FAR);
}

#[test]
fn a_cart_of_a_creators_own_kind_is_driven() {
    let y = seeded("own-cart");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let own = y.makes(1, &cart("cart", DRIVEN), STANDS);
    y.makes(50, FOLD, FOLDED);
    let got = ada.act("eden:ride", own, BTreeMap::new());
    assert_eq!(got.kind, 1, "into it: {got:?}");
    let got = steer(&mut ada, own, BEHIND);
    assert_eq!(got.kind, 1, "round the fold: {got:?}");
    y.comes_to(own, BEHIND);

    // Through a gap that is too narrow for it, there is no way.
    let got = steer(&mut ada, own, FOLDED);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "no-way-for-its-size"),
        "{got:?}"
    );
    // The world is stopped while she drives back: the cart goes on and stands there.
    let got = steer(&mut ada, own, STANDS);
    assert_eq!(got.kind, 1, "back: {got:?}");
    pass(&y.w, Duration::from_secs(1));
    assert!(y.stands(own).is_none(), "on its way");
    drop((ada, server));
    let server = y.serve();
    y.comes_to(own, STANDS);
    drop(server);
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    y.comes_to(own, STANDS);
    y.gets_off(&mut ada, own);

    // A chair on castors: one sits in it, and it goes nowhere.
    let chair = y.makes(120, &cart("chair", ""), CHAIR);
    let got = ada.act("eden:ride", chair, BTreeMap::new());
    assert_eq!(got.kind, 1, "into the chair: {got:?}");
    let got = steer(&mut ada, chair, STANDS);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "not-a-carrier"),
        "{got:?}"
    );
    for said in ["is not a thing one drives", "next: rise", "vehicle section"] {
        assert!(got.detail.contains(said), "{said}: {got:?}");
    }
    y.gets_off(&mut ada, chair);
}

/// A jetty of the creator's own, 1 m by 10 m across the way, its top 450 mm over the water.
const JETTY: &str = r#"{"format":"souls-entry/1","kind":"yard:jetty","owner":"thing",
  "geometry":{"bounds_mm":[1000,600,10000],"solids_mm":[[0,0,500,5000,0,0,600]]}}"#;

/// A steer keeps all of a boat clear, not its middle alone. One of 12 m ends with its bow off the far bank. A small one goes
/// round a jetty across its way, and round another boat right in front of it. Where a weir from bank to bank leaves it no
/// room, it is told what lies there and how far it comes, and right before the weir which way is open.
#[test]
fn a_boat_keeps_clear_with_its_whole_width_and_length() {
    let y = seeded("own-barge");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let [x, z] = MOORED;
    let mut sails = |boat: Id, to: [i64; 2]| {
        let got = ada.act("eden:ride", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "into it: {got:?}");
        let got = steer(&mut ada, boat, to);
        if got.kind != 1 {
            y.gets_off(&mut ada, boat);
            return Err(format!("{} {}", got.reason, got.detail));
        }
        let on = y.course(boat).unwrap().stations;
        let holds = on.iter().max_by_key(|s| s.dwell).unwrap();
        let end = holds.at.x / 1_000;
        let got = ada.act("carrier:land", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "back: {got:?}");
        let home = y.course(boat).unwrap().stations.last().unwrap().at;
        y.until(boat, [home.x / 1_000, home.z / 1_000], true);
        pass(&y.w, Duration::from_secs(3));
        y.gets_off(&mut ada, boat);
        Ok(end)
    };
    let barge = SKIFF
        .replace("yard:skiff", "yard:barge")
        .replace("[1500,700,3400]", "[2200,700,12000]")
        .replace("[[0,0,700,1700,0,0,500]]", "[[0,0,1100,6000,0,0,500]]");
    let long = y.makes(1, &barge, MOORED);
    let bow = sails(long, [POND[1] + 20_000, z]).expect("toward the far bank") + 6_000;
    assert!(
        (POND[1] - 2_000..POND[1]).contains(&bow),
        "its bow at {bow}, the bank at {}",
        POND[1]
    );

    // The point it is told to steer to instead.
    let told = |got: &str| {
        let point = got.split_once("steer it to (").expect(got).1;
        let point = point.split_once(')').unwrap().0.split_once(", ").unwrap();
        [point.0, point.1].map(|m| (m.parse::<f64>().unwrap() * 1000.0).round() as i64)
    };
    let small = y.makes(50, SKIFF, [x, z - 15_000]);
    y.makes(80, JETTY, [x + 9_000, z - 15_000]);
    let past = [OUT[0], z - 15_000];
    assert_eq!(sails(small, past).expect("round the jetty"), OUT[0]);
    // One that lies across the way with no more than its end in it, its middle 6.5 m off.
    let across = barge.replace("yard:barge", "yard:lighter");
    y.makes(110, &across, [x + 5_000, z - 8_500]);
    assert_eq!(sails(small, past).expect("round the end of it"), OUT[0]);

    // What is kept from the rider is in the way all the same, and is not named.
    let got = y.shut_by_kept(small, [x, z - 24_000], [x, z - 20_000]);
    assert!(got.contains("something is in its way"), "{got}");
    told(&got);

    let dory = |name: &str| SKIFF.replace("yard:skiff", name);
    let behind = y.makes(170, &dory("yard:dory"), [x, z + 10_000]);
    y.makes(200, &dory("yard:tender"), [x + 4_000, z + 10_000]);
    let past = [OUT[0], z + 10_000];
    assert_eq!(sails(behind, past).expect("round the tender"), OUT[0]);

    // From bank to bank, but for less than a boat is wide: it is told what lies there, and how far it comes.
    let weir = |name: &str| {
        let wide = JETTY.replace("yard:jetty", name);
        wide.replace("10000", "44000").replace("5000", "22000")
    };
    let middle = (POND[2] + POND[3]) / 2;
    let shut = y.makes(230, &weir("yard:weir"), [x + 25_000, middle]);
    let got = sails(behind, [x + 32_000, z + 10_000]).expect_err("no room to go by");
    let shut = replica::world_model::show(shut);
    let lies = format!("has no room to go by {shut}, which lies in its way");
    for said in ["no-water-route", &lies, "as far as it comes that way"] {
        assert!(got.contains(said), "{said}: {got}");
    }
    let (end, edge) = (told(&got), x + 24_500);
    let bow = end[0] + 1_700;
    assert!(
        (edge - 1_000..edge).contains(&bow),
        "its bow at {bow}, the weir at {edge}"
    );
    assert_eq!(sails(behind, end).expect("up to it"), end[0]);

    // One right before its bow: which, and a way that is open to all of it.
    let near = y.makes(260, &weir("yard:sluice"), [x + 4_200, middle]);
    let got = sails(small, [OUT[0], z - 15_000]).expect_err("it lies there");
    let near = replica::world_model::show(near);
    assert!(got.contains(&format!("{near} is in its way")), "{got}");
    let to = told(&got);
    assert_eq!(sails(small, to).expect("the way it is told"), to[0]);
}
