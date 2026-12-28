//! #11664: a release's entry that takes a place away waits only while somebody uses that place, and comes with the next
//! release once nobody does. Who uses it is asked by the stage and once more at the first start on the staged entries: a
//! Soul may sit down in between. Here: a bench that loses its right seat, and a chest that loses a state field nothing
//! carries. And a world made from a template gets a release's places added at the end of a kind's list, for a Soul and for
//! a thing.

use super::*;

/// The seat that goes: `right`, the bench's second.
const RIGHT: u64 = 2;
/// The one a release adds after it.
const MIDDLE: u64 = 3;

struct Yard {
    d: PathBuf,
    w: Seeded,
    release: PathBuf,
    /// The entries as the world was seeded with them.
    old: BTreeMap<String, Vec<u8>>,
    bench: Id,
    /// The Soul's body, and the next number of what it asks.
    body: Id,
    sequence: u64,
    starts: u32,
}

/// The fields of a section of an entry.
type Section = Vec<(String, json::Value)>;

/// The files under `at`, by name.
fn files(at: &Path) -> BTreeMap<String, Vec<u8>> {
    let all = std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path());
    let name = |p: &Path| p.file_name().unwrap().to_str().unwrap().to_owned();
    all.map(|p| (name(&p), std::fs::read(&p).unwrap()))
        .collect()
}

/// The entry in `file` with its `section` changed `by`.
fn change(file: PathBuf, section: &str, by: &dyn Fn(&mut Section)) {
    let mut e = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(o) = &mut e else {
        panic!("an entry")
    };
    if !o.iter().any(|(k, _)| k == section) {
        o.push((section.into(), json::Value::Obj(Vec::new())));
    }
    let of = o.iter_mut().find(|(k, _)| k == section).unwrap();
    let json::Value::Obj(of) = &mut of.1 else {
        panic!("a section")
    };
    by(of);
    std::fs::write(&file, e.to_json()).unwrap();
}

impl Yard {
    /// A served world with two benches and a chest, stopped again, its Soul born beside the first bench.
    fn new(tag: &str) -> Yard {
        let d = scratch(tag);
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let (old, release) = (d.join("entries"), d.join("release"));
        for f in [&old, &release] {
            std::fs::create_dir_all(f).unwrap();
            for kind in ["body/humanoid", "seating/bench", "storage/chest"] {
                let name = kind.rsplit('/').next().unwrap();
                let (from, to) = (format!("{kind}.json"), format!("{name}.json"));
                std::fs::copy(content.join(from), f.join(to)).unwrap();
            }
        }
        change(release.join("bench.json"), "slots", &|s| {
            s.retain(|(k, _)| k != "right");
        });
        change(old.join("chest.json"), "state", &|s| {
            let field =
                r#"{"n": 62, "type": "int", "default": 1, "audience": {"rule": "everyone"}}"#;
            s.push(("gone_mm".into(), json::parse(field).unwrap()));
        });
        let facts = testworld::generate(1, 0).unwrap().text;
        let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&old));
        let (id, actor) = creator(0xc7);
        static_creator(&w, id);
        let old = files(&w.dir.join("entries"));
        let mut yard = Yard {
            d,
            release,
            old,
            bench: w.root,
            body: w.root,
            sequence: 0,
            starts: 0,
            w,
        };
        let (served, socket) = yard.serve();
        served.line("listening ", 120);
        let (_, rules) = served_copy(&yard.w);
        let mut maker = connect_socket(&socket);
        let mut placed = Vec::new();
        let mut planned = 0;
        for (kind, x) in [
            ("eden:bench", -36),
            ("eden:bench", -31),
            ("eden:chest", -26),
        ] {
            let op = on_ground(&yard.w, &rules, kind, (x * M, 30 * M));
            // Planned at the version the world has by then, which is asked for by the first try.
            for sequence in 2 * placed.len() as u64 + 1.. {
                let bytes = edit_intent(&yard.w, actor, sequence, planned, op.clone());
                maker
                    .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                    .unwrap();
                maker.write_all(&bytes).unwrap();
                let got = socket_answer(&mut maker);
                planned = got.version;
                if got.reason != "edit.stale" {
                    assert_eq!(got.kind, 1, "{kind} is placed: {got:?}");
                    placed.push(got.names[&1]);
                    break;
                }
            }
        }
        yard.bench = placed[0];
        yard.asks(&socket, |hand, w, _| {
            hand.walk_to(w.ground, v3(-38 * M, 0, 32 * M));
        });
        yard.body = body_of(&yard.w, yard.w.souls[0]);
        drop(served);
        yard
    }

    fn serve(&mut self) -> (Served, PathBuf) {
        self.starts += 1;
        let socket = self.d.join(format!("s{}", self.starts));
        let served = serve_with(&self.w, &socket, None);
        (served, socket)
    }

    /// What the Soul asks for is done.
    fn asks(&mut self, socket: &Path, what: impl Fn(&mut Hand, &Seeded, Id)) {
        let mut hand = Hand::new(socket, &self.w, self.w.souls[0]);
        hand.sequence = self.sequence;
        what(&mut hand, &self.w, self.bench);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "{got:?}");
        self.sequence = hand.sequence;
    }

    fn sits(&mut self, socket: &Path) {
        self.sits_in(socket, RIGHT);
    }

    fn sits_in(&mut self, socket: &Path, number: u64) {
        self.asks(socket, |hand, _, bench| {
            let seat = Value::Array(vec![bench.to_value(), Value::Uint(number)]);
            let seat = Value::Array(vec![Value::Bytes(b"seat".to_vec()), seat]);
            let with = BTreeMap::from([(1, Value::Array(vec![seat]))]);
            hand.send("eden:sit", bench, with);
        });
        assert_eq!(self.seat(), Some((self.bench, number)), "it sits there");
    }

    fn rises(&mut self, socket: &Path) {
        self.asks(socket, |hand, _, _| {
            hand.send_to("eden:rise", None, BTreeMap::new());
        });
        assert_eq!(self.seat(), None, "it is up");
    }

    /// The seat the Soul's body is in.
    fn seat(&self) -> Option<(Id, u64)> {
        let copy = served_copy(&self.w).0;
        let node = copy.tree().node(copy.tree().handle(self.body).unwrap());
        let node = node.unwrap();
        node.parent().zip(node.slot())
    }

    fn entries(&self, act: &str) -> String {
        let (code, said) = entries_cmd(act, &self.w.dir, &self.release);
        println!("{act}: {said}");
        assert_eq!(code, 0, "{said}");
        said
    }

    /// The reason an entry of the bench is kept: who sits in the seat that goes, and where.
    fn why(&self) -> String {
        let show = replica::world_model::show;
        format!(
            "eden:bench: slot right is gone, and {} (souls:body) is in it at {}",
            show(self.body),
            show(self.bench)
        )
    }

    /// Which of the bench's and the chest's entries in `folder` are the world's old ones.
    fn old_ones(&self, folder: &str) -> [bool; 2] {
        let now = files(&self.w.dir.join(folder));
        ["eden.bench.json", "eden.chest.json"].map(|f| now[f] == self.old[f])
    }

    fn held(&self) -> String {
        std::fs::read_to_string(self.w.dir.join(supervisor::deploy::ENTRIES_HELD))
            .unwrap_or_default()
    }

    fn swap(&self) {
        supervisor::deploy::swap_entries(&self.w.dir, true).unwrap();
    }
}

#[test]
fn a_seat_that_goes_waits_for_who_sits_in_it_and_comes_when_they_are_up() {
    let mut yard = Yard::new("held-by-use");
    let (served, socket) = yard.serve();
    served.line("listening ", 120);

    // Nobody sits there: both come.
    let said = yard.entries("plan");
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("2 would change"), "{said}");

    // The Soul in the seat holds the bench's entry, and nothing else.
    yard.sits(&socket);
    let said = yard.entries("plan");
    assert!(said.contains("kept: entries.slot-removed: "), "{said}");
    assert!(said.contains(&yard.why()), "{said}");
    assert!(said.contains("1 would change"), "{said}");
    let differ = "eden:bench waits until who is named above is gone; the next release after that brings it; page and \
                  world differ for 2 of it until then: ";
    assert!(said.contains(differ), "{said}");

    // Up, both are staged; down again before the restart, the start asks once more and keeps the bench's.
    yard.rises(&socket);
    let said = yard.entries("stage");
    assert!(said.contains("2 changed and 0 added staged"), "{said}");
    assert_eq!(yard.held(), "");
    yard.sits(&socket);
    drop(served);
    yard.swap();
    assert_eq!(yard.old_ones("entries"), [false, false]);
    let (served, socket) = yard.serve();
    let line = served.line("worldd: entries.slot-removed: ", 120);
    assert!(line.contains(&yard.why()), "{line}");
    let line = served.line("worldd: looked again at who uses what goes, in ", 120);
    assert!(
        line.contains(": 1 kinds keep the world's own entry"),
        "{line}"
    );
    served.line("listening ", 120);
    assert_eq!(yard.old_ones("entries"), [true, false]);
    assert_eq!(yard.old_ones("entries.before"), [true, true], "a way back");
    assert!(yard.held().contains(&yard.why()[12..]), "{}", yard.held());
    assert_eq!(yard.seat(), Some((yard.bench, RIGHT)), "it sits on");

    // Up at last: another start changes nothing, and the next release brings the bench too.
    yard.rises(&socket);
    drop(served);
    let (served, _) = yard.serve();
    served.line("listening ", 120);
    assert_eq!(yard.old_ones("entries"), [true, false]);
    let said = yard.entries("stage");
    assert!(said.contains("1 changed and 0 added staged"), "{said}");
    drop(served);
    yard.swap();
    let (served, _) = yard.serve();
    let line = served.line("worldd: looked again at who uses what goes, in ", 120);
    assert!(line.contains(": 0 kinds keep"), "{line}");
    served.line("listening ", 120);
    assert_eq!(yard.old_ones("entries"), [false, false]);
    assert_eq!(yard.held(), "");
    drop(served);
    let _ = std::fs::remove_dir_all(&yard.d);
}

/// A world asleep through two releases was never started on the first one's entries. The second's stage asks who uses
/// what the first took away, or it would compare two sets that both lack the seat, and the sitter's would go.
#[test]
fn a_release_after_one_the_world_never_started_on_asks_first() {
    let mut yard = Yard::new("held-asleep");
    let (served, socket) = yard.serve();
    served.line("listening ", 120);
    let said = yard.entries("stage");
    assert!(said.contains("2 changed and 0 added staged"), "{said}");
    yard.sits(&socket);
    drop(served);
    yard.swap();

    let said = yard.entries("stage");
    assert!(said.contains(&yard.why()), "{said}");
    assert!(
        said.contains("1 kinds keep the world's own entry"),
        "{said}"
    );
    assert!(said.contains("nothing to stage"), "{said}");
    assert_eq!(yard.old_ones("entries"), [true, false]);
    assert_eq!(yard.old_ones("entries.before"), [true, true]);
    let (served, _) = yard.serve();
    served.line("listening ", 120);
    assert_eq!(yard.old_ones("entries"), [true, false]);
    assert!(yard.held().contains(&yard.why()[12..]), "{}", yard.held());
    assert_eq!(yard.seat(), Some((yard.bench, RIGHT)), "it sits on");
    drop(served);
    let _ = std::fs::remove_dir_all(&yard.d);
}

/// A world made from a template keeps a kind whose hash would change, but not for places added at the end of its list: the
/// bench that stood there has the new seat, a Soul sits in it, and sits there after another start too.
#[test]
fn a_world_made_from_a_template_gets_places_added_at_the_end() {
    let mut yard = Yard::new("held-added");
    super::mended_fork::as_made_from_a_template(&yard.w.dir);
    let place = |text: &str| json::parse(text).unwrap();
    for (name, slot, what) in [
        (
            "bench",
            "middle",
            r#"{"admits": "body", "posture": "sit", "most": 1, "at_mm": [0, 465, 20], "stand": "front_left"}"#,
        ),
        (
            "chest",
            "corner",
            r#"{"admits": "thing", "most": 1, "at_mm": [0, 0, 0]}"#,
        ),
    ] {
        let file = yard.release.join(format!("{name}.json"));
        std::fs::write(&file, &yard.old[&format!("eden.{name}.json")]).unwrap();
        change(file, "slots", &|s| s.push((slot.into(), place(what))));
    }
    let said = yard.entries("plan");
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("2 would change"), "{said}");
    yard.entries("stage");
    yard.swap();

    let (served, socket) = yard.serve();
    served.line("listening ", 120);
    assert_eq!(yard.old_ones("entries"), [false, false]);
    yard.sits_in(&socket, MIDDLE);
    drop(served);
    let (served, socket) = yard.serve();
    served.line("listening ", 120);
    assert_eq!(yard.seat(), Some((yard.bench, MIDDLE)), "it sits on");
    yard.rises(&socket);
    drop(served);
    let _ = std::fs::remove_dir_all(&yard.d);
}
