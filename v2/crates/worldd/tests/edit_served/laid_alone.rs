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
        let left = hold(&self.y.w, self.crew).expect("Soul 2's crew");
        assert_eq!(left.linked, [self.body(1)].into(), "Soul 2 is in its crew");
        self.y.walk(&[(1, (CUP.0 + 400, CUP.1))], "Soul 2 by the cup");
        let cup = self.y.id("cup");
        let got = self.y.hands[1].act("eden:take", cup, BTreeMap::new());
        println!("K9776 the cup: {got:?}");
        assert_eq!(got.kind, 1, "its hands are free: {got:?}");
        assert_eq!(where_is(&self.y.w, cup).0, Some(self.body(1)), "in its hand");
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

/// Soul 1 is back and joins again, and the two put the next part in.
fn the_next(tag: &str, shade: bool) {
    let mut k = laid(tag, shade);
    k.client(0, true, 2);
    let (x, z) = (k.beside, k.along[1]);
    k.y.walk(&[(0, (x, z)), (1, (-x, z))], "Souls 1 and 2");
    k.joins(0);
    k.takes(1, "part:take");
    k.puts(1);
}

#[test]
fn i9776_a_partner_who_is_back_and_it_put_the_next_bent_in() {
    the_next("k9776-p", true);
}

#[test]
fn i9776_a_partner_who_is_back_and_it_put_the_next_frame_in() {
    the_next("k9776-q", false);
}

/// Soul 3 joins, and the two take the part up again from where it lies.
#[test]
fn i9776_it_and_a_helper_take_the_same_part_up_again() {
    let mut k = laid("k9776-u", true);
    let first = k.parts[0];
    let (copy, _) = served_copy(&k.y.w);
    let t = copy.tree();
    let lies = |id: Id| t.handle(id).unwrap();
    let at = sim::ground::scene::xform_to(t, lies(first), lies(k.y.w.ground)).unwrap();
    println!("K9776 it lies at {at:?}");
    let mut got = Vec::new();
    let mut joined = false;
    // PROBE: which places beside the lying part a take is asked from.
    for up in [0, 600, 900, 1_200, 1_800] {
        for side in [1, -1] {
            let to = |x: i64| {
                let d = at.rot.rotate(v3(x * 1000, up * 1000, 0)).unwrap();
                v3(at.pos.x + d.x, 0, at.pos.z + d.z)
            };
            let g = k.y.w.ground;
            for (s, x) in [(1, side * k.beside), (2, -side * k.beside)] {
                k.y.hands[s].walk_to(g, to(x));
                let w = socket_end(&mut k.y.hands[s].s);
                println!("K9776 up {up} side {side} Soul {}: {} {}", s + 1, w.kind, w.reason);
            }
            if !joined {
                k.joins(2);
                joined = true;
            }
            let crew = k.crew;
            let a = k.y.hands[1].act("part:take", crew, Yard::part(first));
            println!("K9776 up {up} side {side} take: {} {} {}", a.kind, a.reason, a.detail);
            got.push(a.kind);
            if a.kind == 1 {
                k.puts(0);
                return;
            }
        }
    }
    panic!("never taken up: {got:?}");
}
