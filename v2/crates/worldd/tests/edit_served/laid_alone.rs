//! A Soul lays the part it holds down by itself, its partner gone (`part:unseat` of a lone holder). From then on the part
//! lies on the ground in nobody's hands: the Soul's hands are free for a cup, for the next part and for the same one, with
//! no leave between. On a timber shade's bents (not a rack), and the next part on a rack bay's frames too.
use super::*;

/// Where the cup stands, mm from the assembly's middle: clear of wherever a part is laid.
const CUP: (i64, i64) = (-4_000, -4_000);

/// A coffee mug on the ground at [`CUP`], by the entry the live kinds have for it.
fn cup(facts: &mut json::Value, entries: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let file = "coffee_mug.json";
    std::fs::copy(root.join("food").join(file), entries.join(file)).unwrap();
    let r = "testworld-coffee-mug@1";
    let hash = replica::ids::sha256(format!("souls/testworld/{r}").as_bytes());
    let int = |v: i64| json::Value::Int(i128::from(v));
    let at = [testworld::SITE_X + CUP.0, 0, testworld::YARD_Z + CUP.1, 0];
    let kind = vec![
        ("ref".into(), json::Value::s(r)),
        (
            "hash".into(),
            json::Value::s(&replica::encode::to_hex(&hash)),
        ),
        ("name".into(), json::Value::s("eden:coffee_mug")),
        ("form".into(), json::Value::s("point")),
    ];
    let thing = vec![
        ("id".into(), json::Value::s("cup")),
        ("def".into(), json::Value::s(r)),
        ("ref".into(), json::Value::s(r)),
        ("parent".into(), json::Value::Null),
        (
            "pose".into(),
            json::Value::Arr(at.into_iter().map(int).collect()),
        ),
        ("scale_ppm".into(), int(1_000_000)),
        ("name".into(), json::Value::s("cup")),
    ];
    let json::Value::Obj(top) = facts else {
        panic!("facts")
    };
    for (k, v) in top {
        match (k.as_str(), v) {
            ("kinds", json::Value::Arr(a)) => a.push(json::Value::Obj(kind.clone())),
            ("things", json::Value::Arr(a)) => a.push(json::Value::Obj(thing.clone())),
            _ => {}
        }
    }
}

/// Soul 2, alone in its crew, has laid the first part down.
fn laid(tag: &str, shade: bool) -> Kept {
    let mut k = Kept::with(tag, shade, cup);
    let (crew, first) = (k.crew, k.parts[0]);
    let part = Yard::part(first);
    k.y.ok(1, "part:unseat", crew, part, "Soul 2 lays it down");
    assert_eq!(where_is(&k.y.w, first).0, Some(k.y.w.ground), "it lies");
    k
}

impl Kept {
    /// The world is killed and started again from its log.
    fn restarted(&mut self) {
        let tick = world_tick(&self.y.w);
        self.y._s.child.kill().unwrap();
        self.y._s.child.wait().unwrap();
        let stopped = Stopped {
            tick,
            from: logged(&self.y.w).len(),
            holds: Vec::new(),
            feet: BTreeMap::new(),
        };
        start(&mut self.y, &stopped);
        pass(&self.y.w, Duration::from_secs(1));
    }

    /// Soul 2 walks to the cup and takes it in a hand, still in its crew.
    fn takes_the_cup(&mut self) {
        let (members, _) = self.in_crew();
        assert_eq!(members, [self.body(1)].into(), "Soul 2 is in its crew");
        self.y
            .walk(&[(1, (CUP.0 + 400, CUP.1))], "Soul 2 by the cup");
        let cup = self.y.id("cup");
        let got = self.y.hands[1].act("eden:take", cup, BTreeMap::new());
        println!("K9776 the cup: {got:?}");
        assert_eq!(got.kind, 1, "its hands are free: {got:?}");
        assert_eq!(
            where_is(&self.y.w, cup).0,
            Some(self.body(1)),
            "in its hand"
        );
    }

    /// Soul `who` joins the crew.
    fn joins(&mut self, who: usize) {
        let what = "it joins";
        let crew = self.crew;
        self.y.ok(who, "activity:join", crew, BTreeMap::new(), what);
        pass(&self.y.w, Duration::from_secs(1));
    }
}

#[test]
fn i9776_who_laid_a_part_down_alone_has_its_hands_free_for_a_cup() {
    laid("k9776-c", true).takes_the_cup();
}

#[test]
fn i9776_so_it_is_after_a_restart() {
    let mut k = laid("k9776-d", true);
    k.restarted();
    k.takes_the_cup();
}

/// Soul 1 is back, the world is killed and started again when `restarted`, Soul 1 joins, and the two put the next part in.
fn the_next(tag: &str, shade: bool, restarted: bool) {
    let mut k = laid(tag, shade);
    k.client(0, true, 2);
    if restarted {
        k.restarted();
    }
    let (x, z) = (k.beside, k.along[1]);
    k.y.walk(&[(0, (x, z)), (1, (-x, z))], "Souls 1 and 2");
    k.joins(0);
    k.takes(1, "part:take");
    k.puts(1);
}

#[test]
fn i9776_a_partner_who_is_back_and_it_put_the_next_bent_in_after_a_restart() {
    the_next("k9776-p", true, true);
}

#[test]
fn i9776_a_partner_who_is_back_and_it_put_the_next_frame_in() {
    the_next("k9776-q", false, false);
}

/// Souls 1 and 3 join, the one that laid the part down leaves, and the two put the next part in: their hands alone are
/// on it.
#[test]
fn i9776_who_laid_it_down_leaves_and_two_who_joined_put_the_next_in() {
    let mut k = laid("k9776-j", true);
    k.client(0, true, 2);
    let (x, z) = (k.beside, k.along[1]);
    k.y.walk(&[(0, (x, z)), (2, (-x, z))], "Souls 1 and 3");
    k.joins(0);
    k.joins(2);
    let crew = k.crew;
    k.y.leave(1, crew);
    k.asks = 0;
    k.takes(1, "part:take");
    k.puts(1);
    let two: std::collections::BTreeSet<Id> = [k.body(0), k.body(2)].into();
    assert_eq!(k.in_crew().0, two, "Soul 2 is out of the crew");
    let (copy, _) = served_copy(&k.y.w);
    let holds = worldd::engine::holds_on(copy.tree(), crew).expect("the crew's holds");
    let on: std::collections::BTreeSet<Id> = holds.holds.iter().map(|h| h.body).collect();
    assert_eq!((holds.load, on), (k.parts[1], two), "whose hands are on it");
}

/// Soul 3 joins, and the two take the part up again from where it lies, one beyond its foot and one beyond its top.
#[test]
fn i9776_it_and_a_helper_take_the_same_part_up_again() {
    let mut k = laid("k9776-u", true);
    let (copy, _) = served_copy(&k.y.w);
    let t = copy.tree();
    let [part, g] = [k.parts[0], k.y.w.ground].map(|id| t.handle(id).unwrap());
    let lies = sim::ground::scene::xform_to(t, part, g).unwrap();
    let ground = k.y.w.ground;
    for (soul, up) in [(1, -340), (2, 2_240)] {
        let d = lies.rot.rotate(v3(0, up * 1000, 0)).unwrap();
        let to = v3(lies.pos.x + d.x, 0, lies.pos.z + d.z);
        k.y.hands[soul].walk_to(ground, to);
        let got = socket_end(&mut k.y.hands[soul].s);
        assert_eq!(got.kind, 1, "Soul {} by the part: {got:?}", soul + 1);
    }
    k.joins(2);
    k.takes(0, "part:take");
}

/// The thing `id` of the facts `things`, stood at `pose` (mm and mdeg) in the frame of `on`, the open ground's for None.
fn stood(things: &mut [json::Value], id: &str, on: Option<&str>, pose: [i64; 4]) {
    let thing = things
        .iter_mut()
        .find(|t| t.get("id").and_then(json::Value::str) == Some(id));
    let thing = thing.expect("a thing of the facts");
    set(thing, "parent", on.map_or(json::Value::Null, json::Value::s));
    let at = pose.map(|v| json::Value::Int(i128::from(v)));
    set(thing, "pose", json::Value::Arr(at.to_vec()));
}

/// The same on the floor of a hall that is turned and stands `up` mm over the ground: Soul 2 lays the bent down on that
/// floor, alone. The crew's node goes to the open ground that holds the hall, at the place where the bent was laid, for
/// a floor takes no crew. The world is killed and started again, and Souls 1 and 2 take the bent up from the floor.
/// (A part cannot be put in on an upper storey: its height is measured from the building's foot, `reach.too-high`.)
fn on_a_floor(tag: &str, up: i64) {
    let d = scratch(tag);
    let (facts, slots) = crate::shade::shade_world(&d, true);
    let mut facts = json::parse(&facts).unwrap();
    let json::Value::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let things = &mut top.iter_mut().find(|(k, _)| k == "things").unwrap().1;
    let json::Value::Arr(things) = things else {
        panic!("things")
    };
    let kept = ["shade-site", "timber-bent-1"];
    things.retain(|t| {
        let id = t.get("id").and_then(json::Value::str).unwrap_or("");
        kept.contains(&id) || !["shade-", "timber-"].iter().any(|p| id.starts_with(p))
    });
    let (floor, x, z) = ("hall/floor-0", 4_000, -15_000);
    stood(things, "hall", None, [0, up, testworld::HALL_Z, 10_000]);
    stood(things, kept[0], Some(floor), [x, 0, z, 0]);
    stood(things, kept[1], Some(floor), [x, 0, z - 1_500, 0]);
    let facts = facts.to_json();
    let nodes = served_nodes(&d, &facts);
    let entries = d.join("entries");
    let w = seed_entries(&d, &facts, 2, (0, 33), Some(&entries));
    let socket = d.join("s");
    let served = serve_clocked(&w, &socket);
    served.line("listening ", 180);
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard {
        w,
        _s: served,
        hands,
        slots,
        nodes,
        x,
        z,
    };
    let [floor, site, bent] = [floor, kept[0], kept[1]].map(|n| y.id(n));
    let go = |y: &mut Yard, to: &[(usize, Vec3)]| {
        for (k, p) in to {
            y.hands[*k].walk_to(floor, *p);
        }
        for (k, _) in to {
            let got = socket_end(&mut y.hands[*k].s);
            assert_eq!(got.kind, 1, "Soul {} on the floor: {got:?}", k + 1);
        }
    };
    let mm = |x: i64, z: i64| v3(x * 1000, 0, z * 1000);
    let (east, west) = (mm(x + 1_350, z - 1_500), mm(x - 1_350, z - 1_500));
    go(&mut y, &[(0, east), (1, west)]);
    let crew = y.crew(0, &[1]);
    y.ok(0, "part:take", crew, Yard::part(bent), "taken in the hall");
    let slot = Value::Uint(y.slots["bent_a"]);
    let place = BTreeMap::from([(1, site.to_value()), (2, slot)]);
    y.ok(0, "part:put", crew, place, "put in in the hall");
    y.leave(0, crew);
    go(&mut y, &[(0, mm(x - 4_000, z + 1_500))]);
    y.ok(1, "part:unseat", crew, Yard::part(bent), "laid down alone");
    let (copy, _) = served_copy(&y.w);
    let t = copy.tree();
    assert_eq!(where_is(&y.w, bent).0, Some(floor), "it lies on the floor");
    let (on, _, at) = where_is(&y.w, crew);
    let [b, f, g] = [bent, floor, y.w.ground].map(|id| t.handle(id).unwrap());
    let over = sim::ground::scene::xform_to(t, b, g).unwrap().pos;
    println!("K9776 {up} mm up: the bent at {over:?}, the crew's node at {at:?} on {on:?}");
    assert_eq!(on, Some(y.w.ground), "the crew's node is on the open ground");
    assert!((at.y - up * 1000).abs() < 50_000, "{up} mm up: {at:?}");
    let off = (at.x - over.x).abs().max((at.z - over.z).abs());
    assert!(off < 2_000_000, "where the bent lies: {at:?}, {over:?}");
    let lies = sim::ground::scene::xform_to(t, b, f).unwrap();
    let beyond = |up: i64| {
        let d = lies.rot.rotate(v3(0, up * 1000, 0)).unwrap();
        v3(lies.pos.x + d.x, 0, lies.pos.z + d.z)
    };
    let tick = world_tick(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let stopped = Stopped {
        tick,
        from: logged(&y.w).len(),
        holds: Vec::new(),
        feet: BTreeMap::new(),
    };
    start(&mut y, &stopped);
    pass(&y.w, Duration::from_secs(1));
    go(&mut y, &[(1, beyond(-340)), (0, beyond(2_240))]);
    y.ok(0, "activity:join", crew, BTreeMap::new(), "Soul 1 joins");
    pass(&y.w, Duration::from_secs(1));
    y.ok(1, "part:take", crew, Yard::part(bent), "taken up again");
    let (on, slot, _) = where_is(&y.w, bent);
    assert_eq!((on, slot.is_some()), (Some(crew), true), "in their hands");
}

#[test]
fn i9776_a_part_laid_down_alone_on_the_floor_of_a_turned_hall_is_taken_up_again() {
    on_a_floor("k9776-f", 0);
}

#[test]
fn i9776_a_part_laid_down_alone_on_a_floor_over_the_ground_is_taken_up_again() {
    on_a_floor("k9776-g", 150);
}
