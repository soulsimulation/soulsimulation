//! A Soul lays the part it holds down by itself, its partner gone (`part:unseat` of a lone holder). From then on the part
//! lies on the ground in nobody's hands: the Soul's hands are free for a cup, for the next part and for the same one, with
//! no leave between. On a timber shade's bents (not a rack), and the next part on a rack bay's frames too.
use super::*;

/// Where the cup stands, mm from the assembly's middle: clear of wherever a part is laid.
const CUP: (i64, i64) = (-4_000, -4_000);

/// A coffee mug on the ground at [`CUP`], by the entry the live kinds have for it.
fn cup(facts: &mut json::Value, entries: &Path) {
    small((facts, entries), ("food", "coffee_mug"), "cup", None);
}

/// A stool there.
fn stool(facts: &mut json::Value, entries: &Path) {
    let solid = [0, 0, 180, 180, 0, 0, 675];
    small(
        (facts, entries),
        ("seating", "stool"),
        "stool",
        Some(&solid),
    );
}

/// A thing on the ground at [`CUP`], of the kind that `family` has under `name`, with a box that walkers go round.
fn small(
    (facts, entries): (&mut json::Value, &Path),
    (family, name): (&str, &str),
    id: &str,
    solid: Option<&[i64]>,
) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let file = format!("{name}.json");
    std::fs::copy(root.join(family).join(&file), entries.join(&file)).unwrap();
    let r = format!("testworld-{}@1", name.replace('_', "-"));
    let hash = replica::ids::sha256(format!("souls/testworld/{r}").as_bytes());
    let int = |v: i64| json::Value::Int(i128::from(v));
    let ints = |v: &[i64]| json::Value::Arr(v.iter().map(|v| int(*v)).collect());
    let at = [testworld::SITE_X + CUP.0, 0, testworld::YARD_Z + CUP.1, 0];
    let kind = vec![
        ("ref".into(), json::Value::s(&r)),
        (
            "hash".into(),
            json::Value::s(&replica::encode::to_hex(&hash)),
        ),
        ("name".into(), json::Value::s(&format!("eden:{name}"))),
        ("form".into(), json::Value::s("point")),
    ];
    let mut thing = vec![
        ("id".into(), json::Value::s(id)),
        ("def".into(), json::Value::s(&r)),
        ("ref".into(), json::Value::s(&r)),
        ("parent".into(), json::Value::Null),
        ("pose".into(), ints(&at)),
        ("scale_ppm".into(), int(1_000_000)),
        ("name".into(), json::Value::s(id)),
    ];
    if let Some(solid) = solid {
        thing.push(("solids".into(), json::Value::Arr(vec![ints(solid)])));
    }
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

/// Soul 2 lays its bent down, and Soul 3 sets a stool down where that will lie: before it in the same tick, or a tick
/// `after` it. The place was chosen before the stool stood there, and the bent waits for its turn (#10418). So the stool
/// waits until it lies, and goes beside it or stays in the hand, with what to do next.
fn set_down_where_it_will_lie(tag: &str, after: bool) {
    let mut k = Kept::with(tag, true, stool);
    let (crew, bent, stool) = (k.crew, k.parts[0], k.y.id("stool"));
    let beside = (CUP.0 + 700, CUP.1);
    k.y.walk(&[(2, beside)], "Soul 3 by the stool");
    let me = k.body(2);
    let thing = vec![Value::Bytes(b"thing".to_vec()), stool.to_value()];
    let named = Value::Array(vec![Value::Array(thing)]);
    let got = k.y.hands[2].act("eden:pick_up", me, BTreeMap::from([(1, named)]));
    assert_eq!(got.kind, 1, "SETUP: the stool in its hand: {got:?}");
    // The bent's middle will lie 2.2 m out from where it stands, a post 850 mm to either side of that; what is set down
    // here goes about 550 mm north of who does.
    let z = k.along[0] - 2_200 - 850 - 575;
    k.y.walk(&[(2, (-1_000, z))], "Soul 3 west of that");
    k.y.walk(&[(2, (0, z))], "Soul 3 south of where it will lie");
    let here = Value::Text(Name::new("place:here").unwrap());
    let here = BTreeMap::from([(1, here)]);
    let [lays, sets] = [1, 2];
    if after {
        k.y.hands[lays].send("part:unseat", crew, Yard::part(bent));
        pass(&k.y.w, Duration::from_millis(50));
        k.y.hands[sets].send("hands:set-down", stool, here);
    } else {
        k.y.hands[sets].send("hands:set-down", stool, here);
        k.y.hands[lays].send("part:unseat", crew, Yard::part(bent));
    }
    let [laid, set] = [lays, sets].map(|n| socket_end(&mut k.y.hands[n].s));
    let (copy, _) = served_copy(&k.y.w);
    let (tree, ground) = (copy.tree(), k.y.w.ground);
    let on = tree.handle(ground).unwrap();
    let lies = sim::ground::scene::xform_to(tree, tree.handle(bent).unwrap(), on).unwrap();
    let (holds, _, at) = where_is(&k.y.w, stool);
    println!("LIES {laid:?}, at {lies:?}; the stool {set:?}, at {at:?}");
    assert_eq!(laid.kind, 1, "the bent is laid down");
    assert_eq!(where_is(&k.y.w, bent).0, Some(ground), "it lies");
    if set.kind != 1 {
        assert_eq!(holds, Some(me), "the stool is in its hand");
        assert!(set.detail.contains("; next: "), "{set:?}");
        return;
    }
    // Between the middle of the stool, 360 mm wide, and that of each post, 100 mm wide.
    for x in [-850, 850] {
        let end = |up: i64| {
            let d = lies.rot.rotate(v3(x * 1000, up * 1000, 0)).unwrap();
            let p = [lies.pos.x + d.x - at.x, lies.pos.z + d.z - at.z];
            p.map(|v| v as f64 / 1e3)
        };
        let ([ax, az], [bx, bz]) = (end(0), end(1_800));
        let (dx, dz) = (bx - ax, bz - az);
        let t = (-(ax * dx + az * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        let off = (ax + t * dx).hypot(az + t * dz);
        println!("LIES the stool is {off:.0} mm from the post at {x}");
        assert!(off >= 225.0, "the bent lies through the stool: {off:.0} mm");
    }
}

#[test]
fn i10418_a_stool_set_down_where_a_bent_will_lie_in_the_same_tick_goes_beside_it() {
    set_down_where_it_will_lie("k10418-same", false);
}

#[test]
fn i10418_a_stool_set_down_where_a_bent_will_lie_while_it_waits_goes_beside_it() {
    set_down_where_it_will_lie("k10418-waits", true);
}
