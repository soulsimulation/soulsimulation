//! #9776: a member goes for good while its crew holds a part that needs two. The world keeps its share of that hold on
//! the crew's node, so the part stands (`sim::structure::F_KEPT`). The share is that hold's alone: once the crew has
//! taken the part out or laid it down, whatever it holds next, the same part too, is held by the hands on it. On a
//! timber shade's two bents (not a rack) and on a rack bay's two frames, each needing two holders here.
use super::*;

/// Soul 1 has gone for good and walked off, Soul 2 holds the first part with the share kept for it. Soul 3 comes to
/// help; Soul 4 stands aside.
struct Kept {
    y: Yard,
    gateway: UnixStream,
    crew: Id,
    site: Id,
    parts: [Id; 2],
    places: [u64; 2],
    /// How far to either side of the assembly's middle a part's holders stand, and how far along it each part is, mm.
    beside: i64,
    along: [i64; 2],
}

impl Kept {
    fn new(tag: &str, shade: bool) -> Kept {
        let d = scratch(tag);
        let (facts, slots) = match shade {
            true => crate::shade::shade_world(&d, true),
            false => deck_world(&d),
        };
        let (site, parts, places, entry, beside, along) = match shade {
            true => (
                "shade-site",
                ["timber-bent-1", "timber-bent-2"],
                ["bent_a", "bent_b"],
                "timber_bent.json",
                1_350,
                1_500,
            ),
            false => (
                "deck-bay",
                ["deck-frame-1", "deck-frame-2"],
                ["upright_a", "upright_b"],
                "rack_upright_12ft.json",
                1_060,
                1_448,
            ),
        };
        // The assembly and its two parts alone: room to lay one down beside it.
        let mut facts = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut facts else {
            panic!("facts")
        };
        let things = &mut top.iter_mut().find(|(k, _)| k == "things").unwrap().1;
        let json::Value::Arr(things) = things else {
            panic!("things")
        };
        things.retain(|t| {
            let id = t.get("id").and_then(json::Value::str).unwrap_or("");
            id == site
                || parts.contains(&id)
                || !["shade-", "timber-", "deck-", "two-by-", "plywood-"]
                    .iter()
                    .any(|p| id.starts_with(p))
        });
        let facts = facts.to_json();
        // Each part needs two to hold it.
        let entries = d.join("entries");
        let path = entries.join(entry);
        let mut kind = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut state = kind.get("state").unwrap().clone();
        let mut needs = state.get("hold_crew").unwrap().clone();
        set(&mut needs, "default", json::Value::Int(2));
        set(&mut state, "hold_crew", needs);
        set(&mut kind, "state", state);
        std::fs::write(path, kind.to_json()).unwrap();

        let nodes = served_nodes(&d, &facts);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let near = ((x - 4_000) / 1000, (z - 5_000) / 1000);
        let w = seed_entries(&d, &facts, 4, near, Some(&entries));
        let socket = d.join("s");
        let served = serve_clocked(&w, &socket);
        served.line("listening ", 120);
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
        y.walk(
            &[(0, (beside, -along)), (1, (-beside, -along))],
            "beside the first part",
        );
        let crew = y.crew(0, &[1]);
        let mut gateway = connect_socket(&socket);
        let all: Vec<(usize, bool)> = (0..4).map(|k| (k, true)).collect();
        let mut k = Kept {
            crew,
            site: y.id(site),
            parts: parts.map(|p| y.id(p)),
            places: places.map(|p| y.slots[p]),
            beside,
            along: [-along, along],
            gateway: gateway.try_clone().unwrap(),
            y,
        };
        k.up(0, "part:take");
        here(&k.y.w, &mut gateway, &all, true);
        here(&k.y.w, &mut gateway, &[(0, false)], false);
        pass(&k.y.w, Duration::from_secs(122));
        let left = hold(&k.y.w, crew).expect("SETUP: the crew holds it");
        assert_eq!(left.linked, [k.body(1)].into(), "SETUP: Soul 1 is out");
        assert_eq!((left.part, left.kept), (k.parts[0], 1), "SETUP: its share");
        assert!(k.stands(0), "SETUP: the part stands");
        k.y.walk(&[(0, (4_500, -4_500))], "Soul 1 walks off");
        k
    }

    fn body(&self, k: usize) -> Id {
        body_of(&self.y.w, self.y.w.souls[k])
    }

    /// Whether part `n` is in its place.
    fn stands(&self, n: usize) -> bool {
        let (on, slot, _) = where_is(&self.y.w, self.parts[n]);
        (on, slot) == (Some(self.site), Some(self.places[n]))
    }

    /// The crew has part `n` in its hands by `verb` (its first member asks) and puts it in its place.
    fn up(&mut self, n: usize, verb: &str) {
        let (asks, crew, part) = (self.asks(), self.crew, self.parts[n]);
        self.y.ok(asks, verb, crew, Yard::part(part), verb);
        let (on, slot, _) = where_is(&self.y.w, part);
        assert_eq!((on, slot.is_some()), (Some(crew), true), "in their hands");
        let place = BTreeMap::from([
            (1, self.site.to_value()),
            (2, Value::Uint(self.places[n])),
        ]);
        self.y.ok(asks, "part:put", crew, place, "in its place");
        assert!(self.stands(n), "the part in its place");
    }

    /// Who asks for the crew: Soul 1 while it is in it, then Soul 2.
    fn asks(&self) -> usize {
        let first = self.body(0);
        match hold(&self.y.w, self.crew) {
            Some(h) if !h.linked.contains(&first) => 1,
            _ => 0,
        }
    }

    /// Soul 3 joins, standing where Soul 1 stood at part `n`, Soul 2 across from it.
    fn helped(&mut self, n: usize) {
        let (x, z) = (self.beside, self.along[n]);
        let to: &[(usize, (i64, i64))] = match n {
            0 => &[(2, (x, z))],
            _ => &[(1, (-x, z)), (2, (x, z))],
        };
        self.y.walk(to, "Souls 2 and 3 beside the part");
        let crew = self.crew;
        let none = BTreeMap::new();
        self.y.ok(2, "activity:join", crew, none, "Soul 3 joins");
        pass(&self.y.w, Duration::from_secs(1));
    }

    /// Part `n` stands in the hands of Souls 2 and 3 and needs both. Soul 3 asks to leave: the part is never left
    /// standing with one of them.
    fn needs_both(&mut self, n: usize) {
        let w = &self.y.w;
        let both = [self.body(1), self.body(2)];
        let on = |w: &Seeded, crew: Id| -> std::collections::BTreeSet<Id> {
            let (copy, _) = served_copy(w);
            let hands = worldd::engine::holds_on(copy.tree(), crew);
            hands
                .filter(|h| h.load == self.parts[n])
                .map(|h| h.holds.iter().map(|k| k.body).collect())
                .unwrap_or_default()
        };
        assert_eq!(on(w, self.crew), both.into(), "SETUP: both hold it");
        let shares = hold(w, self.crew).expect("the crew").kept;
        let crew = self.crew;
        self.y.hands[2].send("activity:leave", crew, BTreeMap::new());
        let mut left = false;
        for _ in 0..60 {
            pass(&self.y.w, Duration::from_millis(500));
            let now = hold(&self.y.w, crew);
            left = now.is_none_or(|h| !h.linked.contains(&both[1]));
            let holding = on(&self.y.w, crew).len();
            assert!(
                !(left && self.stands(n)),
                "Soul 3 is let go and the part stands with {holding} of the 2 it needs, {shares} share kept"
            );
            if left {
                break;
            }
        }
        println!("K9776 Soul 3 out: {left}, the part in its place: {}", self.stands(n));
        assert!(left, "the part is laid down and Soul 3 goes");
        assert_eq!(shares, 0, "no share came along");
    }

    /// Soul 1's client is back. Nothing it was missing from is still held, so nobody is told.
    fn nobody_missing(&mut self) {
        let words = |w: &Seeded| crate::heard::in_log(w, "souls:hold-kept").len();
        assert_eq!(words(&self.y.w), 1, "said once, as Soul 1 went");
        here(&self.y.w, &mut self.gateway, &[(0, true)], false);
        pass(&self.y.w, Duration::from_secs(2));
        assert_eq!(words(&self.y.w), 1, "and no more");
    }
}

/// The gateway says of each Soul named whether its client is here.
fn here(w: &Seeded, gateway: &mut UnixStream, souls: &[(usize, bool)], whole: bool) {
    let rows: Vec<(String, bool)> = souls
        .iter()
        .map(|(k, here)| {
            let s = w.souls[*k];
            let scope = replica::encode::to_hex(&s.scope().0);
            (format!("soul-{scope}-{}", s.counter()), *here)
        })
        .collect();
    let f = worldd::away::frame(&rows, whole);
    let n = u32::try_from(f.len()).unwrap().to_be_bytes();
    gateway.write_all(&n).unwrap();
    gateway.write_all(&f).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    pass(w, Duration::from_millis(100));
}

/// The crew takes the part out and puts the same one back at once.
fn taken_out_and_put_back(tag: &str, shade: bool) {
    let mut k = Kept::new(tag, shade);
    k.helped(0);
    k.up(0, "part:unseat");
    k.nobody_missing();
    k.needs_both(0);
}

/// Soul 2 lays the part down alone, the world is killed and started again when `restarted`, and the crew puts the
/// other part in.
fn laid_down_then_the_next(tag: &str, shade: bool, restarted: bool) {
    let mut k = Kept::new(tag, shade);
    let (crew, first) = (k.crew, k.parts[0]);
    let part = Yard::part(first);
    k.y.ok(1, "part:unseat", crew, part, "Soul 2 lays it down");
    assert_eq!(where_is(&k.y.w, first).0, Some(k.y.w.ground), "it lies");
    let shares = hold(&k.y.w, crew).expect("Soul 2 is in its crew").kept;
    if restarted {
        let stopped = stop(&mut k.y, &[crew]);
        start(&mut k.y, &stopped);
        pass(&k.y.w, Duration::from_secs(1));
    } else {
        k.nobody_missing();
    }
    k.helped(1);
    k.up(1, "part:take");
    k.needs_both(1);
    assert_eq!(shares, 0, "the share ended with the hold it was of");
}

#[test]
fn i9776_a_shades_bent_taken_out_and_put_back_is_held_by_hands_alone() {
    taken_out_and_put_back("k9776-s", true);
}

#[test]
fn i9776_a_bays_frame_taken_out_and_put_back_is_held_by_hands_alone() {
    taken_out_and_put_back("k9776-r", false);
}

#[test]
fn i9776_the_next_bent_is_held_by_hands_alone() {
    laid_down_then_the_next("k9776-n", true, false);
}

#[test]
fn i9776_the_next_bent_after_a_restart_is_held_by_hands_alone() {
    laid_down_then_the_next("k9776-t", true, true);
}

#[test]
fn i9776_the_next_frame_is_held_by_hands_alone() {
    laid_down_then_the_next("k9776-f", false, false);
}
