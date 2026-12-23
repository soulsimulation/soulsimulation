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
