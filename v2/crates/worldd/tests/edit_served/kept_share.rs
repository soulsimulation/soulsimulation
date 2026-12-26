//! #9776: a member goes for good while its crew holds a part that needs two. The world keeps its share of that hold on
//! the crew's node, so the part stands (`sim::structure::F_KEPT`). The share is that hold's alone: once the crew has
//! taken the part out or laid it down, whatever it holds next, the same part too, is held by the hands on it. On a
//! timber shade's two bents (not a rack) and on a rack bay's two frames, each needing two holders here.
use super::*;

#[path = "laid_alone.rs"]
mod laid_alone;

/// Soul 1 has gone for good and walked off, Soul 2 holds the first part with the share kept for it. Soul 3 comes to
/// help; Soul 4 stands aside.
struct Kept {
    y: Yard,
    gateway: UnixStream,
    crew: Id,
    /// Who asks for the crew: Soul 1 (0) while it is in it, then Soul 2.
    asks: usize,
    site: Id,
    parts: [Id; 2],
    places: [u64; 2],
    /// How far to either side of the assembly's middle a part's holders stand, and how far along it each part is, mm.
    beside: i64,
    along: [i64; 2],
}

impl Kept {
    fn new(tag: &str, shade: bool) -> Kept {
        Kept::with(tag, shade, |_, _| ())
    }

    /// [`Kept::new`] in a world whose facts and entries' folder `more` adds to.
    fn with(tag: &str, shade: bool, more: impl Fn(&mut json::Value, &Path)) -> Kept {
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
        // Each part needs two to hold it.
        let entries = d.join("entries");
        more(&mut facts, &entries);
        let facts = facts.to_json();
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
            asks: 0,
            site: y.id(site),
            parts: parts.map(|p| y.id(p)),
            places: places.map(|p| y.slots[p]),
            beside,
            along: [-along, along],
            gateway: gateway.try_clone().unwrap(),
            y,
        };
        k.takes(0, "part:take");
        k.puts(0);
        here(&k.y.w, &mut gateway, &all, true);
        here(&k.y.w, &mut gateway, &[(0, false)], false);
        pass(&k.y.w, Duration::from_secs(122));
        let left = hold(&k.y.w, crew).expect("SETUP: the crew holds it");
        assert_eq!(left.linked, [k.body(1)].into(), "SETUP: Soul 1 is out");
        assert_eq!((left.part, left.kept), (k.parts[0], 1), "SETUP: its share");
        assert!(k.stands(0), "SETUP: the part stands");
        assert_eq!(k.words().len(), 1, "SETUP: said once, as Soul 1 went");
        k.asks = 1;
        k.y.walk(&[(0, (5_000, 0))], "Soul 1 walks off");
        k
    }

    fn body(&self, k: usize) -> Id {
        body_of(&self.y.w, self.y.w.souls[k])
    }

    /// The crew's members and the shares it keeps, whether it holds a part or not.
    fn in_crew(&self) -> (std::collections::BTreeSet<Id>, u64) {
        let (copy, _) = served_copy(&self.y.w);
        let t = copy.tree();
        let fields = t.node(t.handle(self.crew).expect("the crew")).unwrap();
        let kept = match fields.fields().get(&sim::structure::F_KEPT) {
            Some(Value::Uint(k)) => *k,
            _ => 0,
        };
        let links = t.links_at(self.crew);
        let members = links
            .iter()
            .filter(|e| t.ty(e).as_str() == replica::activity::MEMBER);
        (members.map(|e| e.other).collect(), kept)
    }

    /// Whether part `n` is in its place.
    fn stands(&self, n: usize) -> bool {
        let (on, slot, _) = where_is(&self.y.w, self.parts[n]);
        (on, slot) == (Some(self.site), Some(self.places[n]))
    }

    /// The crew takes part `n` in its hands: from where it stands loose (`part:take`) or out of its place.
    fn takes(&mut self, n: usize, verb: &str) {
        let (asks, crew, part) = (self.asks, self.crew, self.parts[n]);
        self.y.ok(asks, verb, crew, Yard::part(part), verb);
        let (on, slot, _) = where_is(&self.y.w, part);
        assert_eq!((on, slot.is_some()), (Some(crew), true), "in their hands");
    }

    /// Part `n` goes from the crew's hands into its place, and they hold it there.
    fn puts(&mut self, n: usize) {
        let place = BTreeMap::from([(1, self.site.to_value()), (2, Value::Uint(self.places[n]))]);
        let (asks, crew) = (self.asks, self.crew);
        self.y.ok(asks, "part:put", crew, place, "in its place");
        assert!(self.stands(n), "the part in its place");
    }

    /// Souls 2 and 3 on either side of the assembly, `z` mm along it.
    fn both_at(&mut self, z: i64) {
        let x = self.beside;
        self.y.walk(&[(1, (-x, z)), (2, (x, z))], "Souls 2 and 3");
    }

    /// Soul 3 joins where Soul 1 stood, and the two take the first part out of its place.
    fn taken_out(&mut self) {
        let at = (self.beside, self.along[0]);
        self.y.walk(&[(2, at)], "Soul 3 beside the part");
        let (crew, none) = (self.crew, BTreeMap::new());
        self.y.ok(2, "activity:join", crew, none, "Soul 3 joins");
        pass(&self.y.w, Duration::from_secs(1));
        self.takes(0, "part:unseat");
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
        println!(
            "K9776 Soul 3 out: {left}, the part in its place: {}",
            self.stands(n)
        );
        assert!(left, "the part is laid down and Soul 3 goes");
        assert_eq!(shares, 0, "no share came along");
    }

    /// Each `souls:hold-kept` in the log: why, and the Soul it names.
    fn words(&self) -> Vec<(Value, Value)> {
        crate::heard::in_log(&self.y.w, "souls:hold-kept")
            .into_iter()
            .map(|h| (h.fields[&3].clone(), h.fields[&4].clone()))
            .collect()
    }

    /// Soul `k`'s client is there or not, and stays so for `long`.
    fn client(&mut self, k: usize, there: bool, long: u64) {
        here(&self.y.w, &mut self.gateway, &[(k, there)], false);
        pass(&self.y.w, Duration::from_secs(long));
    }

    /// Soul 1's client is back. Nothing it was missing from is still held, so nobody is told.
    fn nobody_missing(&mut self) {
        let before = self.words();
        self.client(0, true, 2);
        assert_eq!(self.words(), before, "nobody is said to be back");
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
    k.taken_out();
    k.puts(0);
    k.nobody_missing();
    k.needs_both(0);
}

#[test]
fn i9776_a_shades_bent_taken_out_and_put_back_is_held_by_hands_alone() {
    taken_out_and_put_back("k9776-s", true);
}

#[test]
fn i9776_a_bays_frame_taken_out_and_put_back_is_held_by_hands_alone() {
    taken_out_and_put_back("k9776-r", false);
}

/// The crew takes the part out and sets it down out of the way, the world is killed and started again when `restarted`,
/// and the crew puts the other part in.
fn the_next(tag: &str, shade: bool, restarted: bool) {
    let mut k = Kept::new(tag, shade);
    let crew = k.crew;
    k.taken_out();
    k.both_at(-4_500);
    k.y.ok(1, "carry:set-down", crew, BTreeMap::new(), "set down");
    pass(&k.y.w, Duration::from_secs(2));
    let on = where_is(&k.y.w, k.parts[0]).0;
    assert_eq!(on, Some(k.y.w.ground), "SETUP: the first part is down");
    if restarted {
        let tick = world_tick(&k.y.w);
        k.y._s.child.kill().unwrap();
        k.y._s.child.wait().unwrap();
        let stopped = Stopped {
            tick,
            from: logged(&k.y.w).len(),
            holds: Vec::new(),
            feet: BTreeMap::new(),
        };
        start(&mut k.y, &stopped);
        pass(&k.y.w, Duration::from_secs(1));
    }
    k.both_at(k.along[1]);
    k.takes(1, "part:take");
    k.puts(1);
    k.needs_both(1);
}

#[test]
fn i9776_the_next_bent_after_a_restart_is_held_by_hands_alone() {
    the_next("k9776-n", true, true);
}

#[test]
fn i9776_the_next_frame_is_held_by_hands_alone() {
    the_next("k9776-f", false, false);
}

/// Soul 2 lays the part down alone: the share kept for Soul 1 ends with the hold, and Soul 1 is missing from none.
#[test]
fn i9776_a_part_laid_down_alone_has_no_share_kept() {
    let mut k = Kept::new("k9776-l", true);
    let (crew, first) = (k.crew, k.parts[0]);
    let part = Yard::part(first);
    k.y.ok(1, "part:unseat", crew, part, "Soul 2 lays it down");
    assert_eq!(where_is(&k.y.w, first).0, Some(k.y.w.ground), "it lies");
    let (members, kept) = k.in_crew();
    assert_eq!(members, [k.body(1)].into(), "Soul 2 alone is in its crew");
    assert_eq!(kept, 0, "the share ended with the hold it was of");
    k.nobody_missing();
}

/// #10926: the one who holds a part alone is at it still after a restart in the middle of it, though its client has been
/// away for longer than the time by then, counted from before the restart: when it is back in time, nothing is said of
/// it. When it is not, it holds on as it would have without the restart, and that is said once.
// The waits are real: a world started again so runs on the machine's clock.
#[allow(clippy::disallowed_methods)]
fn alone_over_a_restart(tag: &str, back: bool) {
    let mut k = Kept::new(tag, true);
    k.client(1, false, 100);
    let holds = |k: &Kept| {
        let h = hold(&k.y.w, k.crew).expect("the crew holds it");
        (h.linked, h.part, h.kept, k.stands(0))
    };
    let (before, said) = (holds(&k), k.words());
    let feet = body_at(&k.y.w, k.body(1));
    assert_eq!(before.0, [k.body(1)].into(), "SETUP: alone");
    let tick = world_tick(&k.y.w);
    k.y._s.child.kill().unwrap();
    k.y._s.child.wait().unwrap();
    CLOCKS.lock().unwrap().remove(&k.y.w.dir);
    let soon = [("WORLDD_GONE_AFTER_MS", "6000")];
    k.y._s = super::super::super::member_part::restart_on_time_as(&k.y.w, tick, &soon);
    k.y._s.line("listening ", 120);
    k.gateway = connect_socket(&k.y.w.dir.with_file_name("r"));
    let rows = [(0, false), (1, false), (2, true), (3, true)];
    here(&k.y.w, &mut k.gateway, &rows, true);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!((holds(&k), k.words()), (before.clone(), said.clone()));
    if back {
        k.client(1, true, 0);
    }
    std::thread::sleep(Duration::from_secs(12));
    println!("#10926 {tag}: {:?} {:?}", holds(&k), k.words());
    assert_eq!(holds(&k), before, "it holds on and the part stands");
    let off = body_at(&k.y.w, k.body(1));
    let off = ((off.x - feet.x).pow(2) + (off.z - feet.z).pow(2)).isqrt();
    assert!(off < 50_000, "nobody was moved: {off} µm");
    let mut now = said;
    if !back {
        let why = Value::Text(Name::new(replica::activity::MEMBER_GONE).unwrap());
        now.push((why, k.y.w.souls[1].to_value()));
    }
    assert_eq!(k.words(), now, "said once, and only of one who is gone");
}

#[test]
fn i10926_one_who_holds_a_part_alone_over_a_restart_is_back_in_time() {
    alone_over_a_restart("k10926-b", true);
}

#[test]
fn i10926_one_who_holds_a_part_alone_over_a_restart_and_stays_away_holds_on() {
    alone_over_a_restart("k10926-g", false);
}

/// The crew takes the part out and puts it back, and then Soul 3 goes for good too: it is missing from this hold, Soul 1
/// from none that is left.
#[test]
fn i9776_who_is_said_to_be_back_was_missing_from_this_hold() {
    let mut k = Kept::new("k9776-b", true);
    k.taken_out();
    k.puts(0);
    k.client(2, false, 122);
    let left = hold(&k.y.w, k.crew).expect("the crew");
    assert_eq!(left.linked, [k.body(1)].into(), "SETUP: Soul 3 is out");
    assert_eq!(left.kept, 1, "one share, Soul 3's");
    let named = |why: &str, who: usize| {
        let why = Value::Text(Name::new(why).unwrap());
        (why, k.y.w.souls[who].to_value())
    };
    let gone = replica::activity::MEMBER_GONE;
    let mut said = vec![named(gone, 0), named(gone, 2)];
    let back = named(replica::activity::MEMBER_BACK, 2);
    assert_eq!(k.words(), said, "each said once to be missing");
    k.nobody_missing();
    k.client(2, true, 2);
    said.push(back);
    assert_eq!(k.words(), said, "Soul 3 is back");
}
