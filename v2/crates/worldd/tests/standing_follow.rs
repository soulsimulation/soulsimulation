//! #5735 B6: a served standing follower passes a stationary stranger at walker clearance.
//! These tests use fresh synthetic worlds and read every body row, including parts with no effects.
#![allow(clippy::disallowed_methods)]
use testkit::crate_world::{crate_entry, facts};

include!("standing_follow/support.rs");

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::var_os("SOULS_TEST_SCRATCH").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/walk-map"),
        PathBuf::from,
    );
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = root.join(format!("{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

fn p(x: i64, z: i64) -> Vec3 {
    Vec3::new(-36 * M + x, 0, 30 * M + z)
}

struct Case {
    w: Seeded,
    _process: Served,
    socket: PathBuf,
    hands: Vec<Hand>,
    nodes: BTreeMap<String, Id>,
}

impl Case {
    fn new(tag: &str) -> Self {
        Self::with_solids(tag, true)
    }

    fn with_solids(tag: &str, recorded_solids: bool) -> Self {
        let d = scratch(tag);
        let text = facts(&d, recorded_solids);
        let nodes = import_eden::load(&text)
            .unwrap()
            .nodes
            .into_iter()
            .collect();
        let w = seed_entries(&d, &text, 3, (-42, 35), Some(&d.join("entries")));
        // #7515: its sockets in a short folder, never under the checkout (`world_child::socket_dir`).
        let socket = world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s");
        let process = serve_with(&w, &socket, None);
        process.line("listening ", 120);
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        let mut c = Self {
            w,
            _process: process,
            socket,
            hands,
            nodes,
        };
        for i in 0..3 {
            c.walk(i, p(-6 * M + i as i64 * 2 * M, 5 * M));
        }
        c
    }

    fn walk(&mut self, hand: usize, to: Vec3) -> Got {
        let got = self.aim(hand, to);
        assert_eq!(got.kind, 1, "walk: {}", got.why);
        got
    }

    fn aim(&mut self, hand: usize, to: Vec3) -> Got {
        self.hands[hand].walk_to(self.w.ground, to);
        socket_end(&mut self.hands[hand].s)
    }

    fn at(&self, hand: usize) -> Vec3 {
        last_row(&self.w, body_of(&self.w, self.w.souls[hand])).expect("body row")
    }

    fn crew(&mut self, name: &str, at: Vec3, load: &json::Value) -> Id {
        self.crew_members(name, at, load, false)
    }

    fn crew_members(&mut self, name: &str, at: Vec3, load: &json::Value, side: bool) -> Id {
        let [back, front] = sim::activity::carry::Load::of(load).unwrap().places();
        for (i, z) in [(0, front), (1, back)] {
            self.walk(i, Vec3::new(at.x - 2 * M, 0, at.z + z));
            self.walk(i, Vec3::new(at.x, 0, at.z + z));
        }
        let body = body_of(&self.w, self.w.souls[1]);
        let got = self.hands[0].act(
            "activity:offer",
            self.w.ground,
            BTreeMap::from([
                (1, pinned_activity(&self.w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![body.to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "offer: {got:?}");
        let crew = created_by(&self.w, &got.entries, "mars:carry_activity@");
        let got = self.hands[1].act("activity:accept", crew, BTreeMap::new());
        assert_eq!(got.kind, 1, "accept: {got:?}");
        if side {
            self.walk(2, Vec3::new(at.x - 750_000, 0, at.z));
            let joined = self.hands[2].act(
                "activity:join",
                crew,
                BTreeMap::from([(1, Value::Text(Name::new("mars:side").unwrap()))]),
            );
            assert_eq!(joined.kind, 1, "third member joins before lift: {joined:?}");
        }
        let got = self.hands[0].act(
            "carry:lift",
            crew,
            BTreeMap::from([(1, self.nodes[name].to_value())]),
        );
        assert_eq!(got.kind, 1, "lift: {got:?}");
        self.settle();
        crew
    }

    fn settle(&self) {
        let bodies: Vec<_> = self.w.souls.iter().map(|s| body_of(&self.w, *s)).collect();
        rest(&self.w, &self.socket, &bodies);
    }

    fn carry(&mut self, by: Vec3) {
        let a = self.at(0);
        let goal = Vec3::new(a.x + by.x, 0, a.z + by.z);
        self.walk(0, goal);
        self.settle();
        assert!(
            distance(self.at(0), goal) < 50_000,
            "the carry reached its destination"
        );
    }
}

// The live sync and log-row readers are shared with the tested restart reader, copied as new fixture code.

fn distance(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

#[test]
fn b6_a_carry_follower_keeps_a_walkers_distance_from_strangers() {
    let mut c = Case::new("b6");
    c.crew("crate", p(0, 8 * M), &crate_entry());
    let follower = c.at(1);
    let stranger = Vec3::new(follower.x + 2 * M, 0, follower.z);
    c.walk(2, stranger);
    let stranger_at = c.at(2);
    let before = logged(&c.w).len();
    c.carry(Vec3::new(4 * M, 0, 0));
    let follower = body_of(&c.w, c.w.souls[1]);
    let stranger_body = body_of(&c.w, c.w.souls[2]);
    let mut seen = 0;
    for part in &logged(&c.w)[before..] {
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            if let Some((_, pose, _)) = rows
                .iter()
                .filter_map(worldd::bodies::read_row)
                .find(|(body, _, _)| *body == stranger_body)
            {
                assert_eq!(pose.position, stranger_at, "the stranger stays stationary");
            }
            for (_, pose, _) in rows
                .iter()
                .filter_map(worldd::bodies::read_row)
                .filter(|(b, _, _)| *b == follower)
            {
                seen += 1;
                assert!(
                    distance(pose.position, stranger_at)
                        >= 2 * skills::route::ROOM + skills::route::SLACK,
                    "B6: follower overlaps stranger: follower {:?}, stranger {:?}, distance {}",
                    pose.position,
                    stranger_at,
                    distance(pose.position, stranger_at)
                );
            }
        }
    }
    assert!(seen > 5, "the follower was observed");
    assert!(
        c.at(1).x > stranger.x + 2 * skills::route::ROOM + skills::route::SLACK,
        "the follower passed the stranger instead of stopping before it"
    );
}
