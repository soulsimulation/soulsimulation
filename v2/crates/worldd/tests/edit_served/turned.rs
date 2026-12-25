//! #10197: a world made before its tiles were kept in blocks, turned at the one start its operator asked for
//! (`supervisor::tiles`), and back: it is the same world, wherever the process ends it is the old one or the turned one,
//! whole, and a world nobody asked for goes on as it was.
use super::*;
use replica::effects::{Header, NodeState, Part, State};
use replica::tree::{F_IN_BLOCKS, mark};
use sim::log::{FileStore, Log};
use supervisor::deploy::{as_kept, rollback_check, schemas_said};
use supervisor::tiles::{self, Form, KEPT, State as Is, Step};

/// A field of 256 KiB of rows on the ground, kept in blocks where a world keeps its tiles so.
const FIELD: u64 = 90;

fn row(k: u64, b: u8) -> Value {
    let bytes = Value::Bytes(vec![b; 4096]);
    Value::Array(vec![Value::Uint(k), Value::Uint(0), bytes])
}

/// A seeded world as a build from before blocks made it: its header says nothing of them, and every record names that.
fn made_before(w: &Seeded) {
    let path = w.dir.join("header");
    let is = Header::read(&std::fs::read(&path).unwrap()).unwrap();
    let Value::Map(mut m) = decode(is.stored()).unwrap().value else {
        panic!("a header is a map")
    };
    assert_eq!(m.remove(&8), Some(Value::Uint(1)), "one record made it");
    let was = Header::read(&encode(&Value::Map(m)).unwrap()).unwrap();
    assert!(!was.tiles_in_blocks());
    let log = w.dir.join("log");
    let (old, found) = Log::open(FileStore::open(&log).unwrap(), 1).unwrap();
    drop(old.close());
    std::fs::remove_file(&log).unwrap();
    let (mut new, _) = Log::open(FileStore::open(&log).unwrap(), 1).unwrap();
    for bytes in &found.records {
        let part = Part::of_effects(was.hash().to_bytes(), Part::read(bytes).unwrap().effects);
        new.append(part.unwrap().stored().to_vec()).unwrap();
    }
    new.wait_durable(found.records.len() as u64).unwrap();
    drop(new.close());
    std::fs::write(&path, was.stored()).unwrap();
}

/// One world's edits, each asked again until it is not stale.
struct Edits<'a> {
    w: &'a Seeded,
    actor: Actor,
    sequence: u64,
    planned: u64,
}

impl Edits<'_> {
    fn ask(&mut self, world: &mut UnixStream, asked: Asked) -> Got {
        loop {
            self.sequence += 1;
            let bytes = asked_intent(self.w, self.actor, self.sequence, self.planned, &asked);
            let long = u32::try_from(bytes.len()).unwrap();
            world.write_all(&long.to_be_bytes()).unwrap();
            world.write_all(&bytes).unwrap();
            let got = socket_answer(world);
            self.planned = self.planned.max(got.version);
            if got.reason != "edit.stale" {
                return got;
            }
        }
    }

    fn done(&mut self, world: &mut UnixStream, asked: Asked) {
        let got = self.ask(world, asked);
        assert_eq!(got.kind, 1, "{got:?}");
    }

    fn rows(&self, rows: Vec<Value>) -> Asked {
        let node = Ref::Node(self.w.ground);
        let field = FIELD;
        Asked::Batch(vec![Op::Rows { node, field, rows }], None)
    }
}

fn up(w: &Seeded, socket: &Path, envs: &[(&str, &str)]) -> (Served, UnixStream) {
    let s = serve_by(this_build(), w, socket, None, &[], envs);
    s.line("listening ", 60);
    let world = connect_socket(socket);
    let within = Some(Duration::from_secs(60));
    world.set_read_timeout(within).unwrap();
    (s, world)
}

/// The world made before, with its field of tiles, a wall and a Soul in it, stopped.
fn world(tag: &str) -> (PathBuf, Seeded, Actor) {
    let d = scratch(tag);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed(&d, &text, 1, (-40, 30));
    made_before(&w);
    let (id, actor) = creator(0xc3);
    static_creator(&w, id);
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let mut e = Edits {
        w: &w,
        actor,
        sequence: 0,
        planned: 0,
    };
    let to = Value::Array((0..64).map(|k| row(k, 1)).collect());
    let node = Ref::Node(w.ground);
    let field = FIELD;
    let laid = Asked::Batch(vec![Op::Set { node, field, to }], None);
    e.done(&mut world, laid);
    e.done(
        &mut world,
        Asked::Batch(vec![wall(&w, -30 * M, 30 * M)], None),
    );
    drop((s, world));
    (d, w, actor)
}

/// A copy of the stopped world `w` beside it.
fn twin(d: &Path, w: &Seeded, name: &str) -> Seeded {
    let dir = d.join(name);
    let copied = Command::new("cp").arg("-R").arg(&w.dir).arg(&dir).status();
    assert!(copied.expect("cp").success());
    Seeded {
        dir,
        souls: w.souls.clone(),
        wall: w.wall.clone(),
        ..*w
    }
}

fn state(w: &Seeded) -> State {
    served_copy(w).0.tree().to_state()
}

/// Whether the world on the disk says that it was turned.
fn turned(w: &Seeded) -> bool {
    state(w).nodes[&w.root].fields.get(&F_IN_BLOCKS) == Some(&mark())
}

/// Every thing of the world as `s` has it, its root without the word that it was turned, and without its hour's light and
/// weather, which the running world writes as its time goes on.
fn things(w: &Seeded, s: &State) -> BTreeMap<Id, NodeState> {
    use replica::{sky, time};
    let mut nodes = s.nodes.clone();
    let root = nodes.get_mut(&w.root).expect("the root");
    for of_time in [
        F_IN_BLOCKS,
        time::F_CLOCK_WORLD,
        time::F_CLOCK_REAL,
        time::F_CLOCK_RATE,
        sky::F_LIGHT,
        sky::F_LIGHT_NEXT,
        sky::F_DATE,
        sky::F_WEEKDAY,
        sky::F_DAY_NEXT,
        sky::F_WEATHER,
        sky::F_CLOUD,
        sky::F_RAIN,
        sky::F_WIND,
        sky::F_WEATHER_NEXT,
        sky::F_STRIKE,
    ] {
        root.fields.remove(&of_time);
    }
    nodes
}

fn same(w: &Seeded, what: &str, was: &State, is: &State) {
    let (was_nodes, is_nodes) = (things(w, was), things(w, is));
    for (id, n) in &was_nodes {
        let now = is_nodes.get(id);
        assert!(now.is_some(), "{what}: {id:?} is gone");
        let now = now.expect("there");
        let other = |f: &&u64| n.fields.get(f) != now.fields.get(f);
        let fields: Vec<_> = n
            .fields
            .keys()
            .chain(now.fields.keys())
            .filter(other)
            .collect();
        assert!(fields.is_empty(), "{what}: {id:?}: fields {fields:?}");
        assert!(n == now, "{what}: {id:?}: {n:?} is {now:?}");
    }
    assert_eq!(was_nodes.len(), is_nodes.len(), "{what}: more things");
    assert_eq!(was.links, is.links, "{what}: the links");
}

fn step(w: &Seeded) -> Option<Is> {
    Step::read(&w.dir).unwrap().map(|s| s.state)
}

fn ask(w: &Seeded) -> std::process::Output {
    ask_for(w, Form::Blocks)
}

fn ask_for(w: &Seeded, into: Form) -> std::process::Output {
    let mut c = Command::new(this_build());
    let into = match into {
        Form::Blocks => "--into-blocks",
        Form::OnePiece => "--into-one-piece",
    };
    let c = c.args(["tiles", into, "--dir"]).arg(&w.dir);
    c.env_remove("WORLDD_BUILD").output().unwrap()
}

/// Turns `w` in one start, which ends once it is done.
fn turn(d: &Path, w: &Seeded, into: Form) -> Step {
    let said = ask_for(w, into);
    assert!(said.status.success(), "{said:?}");
    let up = up(w, &d.join("t"), &[]);
    let done = ended(w);
    drop(up);
    println!("{}: {}", into.name(), done.said);
    done
}

/// Whether a rollback to a build from before blocks may take the world.
fn may_go_back(w: &Seeded) -> bool {
    let first = supervisor::deploy::FIRST_KEPT;
    let kept = first.map(|k| format!("kept-reads {k}\nkept-writes {k}\n"));
    let old = schemas_said(&format!("reads s\nwrites s\n{}", kept.concat()));
    let said = Command::new(this_build()).arg("schemas").output().unwrap();
    let said = String::from_utf8(said.stdout).unwrap();
    assert!(said.lines().any(|l| l == tiles::SAYS), "{said}");
    let mut new = schemas_said(&said);
    (new.reads, new.writes) = (old.reads.clone(), old.writes.clone());
    rollback_check(&old, &as_kept(new, &old, &w.dir), true).is_ok()
}

/// Waits until the step has come to an end, and says which.
fn ended(w: &Seeded) -> Step {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let s = Step::read(&w.dir).unwrap().expect("a step");
        if matches!(s.state, Is::Turned | Is::Refused) {
            return s;
        }
        assert!(Instant::now() < end, "{s:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn i10197_a_world_made_before_is_turned_at_the_start_it_was_asked_for() {
    let (d, w, actor) = world("turn");
    let was = state(&w);
    assert!(!turned(&w) && may_go_back(&w));
    // What a start does to the world by itself.
    let plain = twin(&d, &w, "plain");
    drop(up(&plain, &d.join("p"), &[]));
    same(&w, "a start nobody asked anything of", &was, &state(&plain));
    assert!(!turned(&plain) && may_go_back(&plain) && step(&plain).is_none());

    let said = ask(&w);
    assert!(said.status.success(), "{said:?}");
    assert_eq!(step(&w), Some(Is::Asked));
    assert!(may_go_back(&w), "nothing is done yet");
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let done = ended(&w);
    println!("{}", done.said);
    assert_eq!(done.state, Is::Turned, "{}", done.said);
    let health = std::fs::read_to_string(w.dir.join("health.json")).unwrap();
    println!(
        "{}",
        &health[health.find("\"tiles\"").unwrap_or(0)..]
            .chars()
            .take(300)
            .collect::<String>()
    );
    // Nothing from before the start can be undone, as after any start.
    let mut e = Edits {
        w: &w,
        actor,
        sequence: 100,
        planned: 0,
    };
    let got = e.ask(&mut world, Asked::Undo);
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.before-start"));
    // No creator writes the word, nor takes it back.
    for to in [Value::Uint(0), mark()] {
        let node = Ref::Node(w.root);
        let field = F_IN_BLOCKS;
        let got = e.ask(
            &mut world,
            Asked::Batch(vec![Op::Set { node, field, to }], None),
        );
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.tiles-in-blocks"));
    }
    drop((s, world));
    assert!(turned(&w) && !may_go_back(&w));
    same(&w, "turned", &was, &state(&w));
    let copy = tiles::kept(&w.dir).expect("a copy");
    println!("{KEPT}: {copy:?}");

    // It goes on: an edit, its undo and its redo, and another start.
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let dug = e.rows(vec![row(5, 9)]);
    e.done(&mut world, dug);
    e.done(&mut world, Asked::Undo);
    e.done(&mut world, Asked::Redo);
    drop((s, world));
    let mut dug = was.clone();
    let ground = dug.nodes.get_mut(&w.ground).unwrap();
    if let Some(Value::Array(rows)) = ground.fields.get_mut(&FIELD) {
        rows[5] = row(5, 9);
    }
    same(&w, "turned and dug", &dug, &state(&w));
    drop(up(&w, &d.join("s"), &[]));
    same(&w, "started again", &dug, &state(&w));
    assert_eq!(step(&w), Some(Is::Turned));
    // Asked again, nothing is to be done.
    let again = ask(&w);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("tiles.in-blocks"));

    // The copy is the world as it stood, and a start goes on from it.
    let back = twin(&d, &w, "back");
    std::fs::remove_dir_all(back.dir.join("checkpoints")).unwrap();
    std::fs::remove_dir_all(back.dir.join("views")).unwrap();
    for e in std::fs::read_dir(w.dir.join(KEPT)).unwrap() {
        let from = e.unwrap().path();
        let to = back.dir.join(from.file_name().unwrap());
        let _ = std::fs::remove_dir_all(&to);
        let copied = Command::new("cp").arg("-R").arg(&from).arg(&to).status();
        assert!(copied.unwrap().success());
    }
    std::fs::remove_file(back.dir.join(tiles::STEP)).unwrap();
    // It makes its views anew, a moment after it serves.
    let run = up(&back, &d.join("b"), &[]);
    let is = state(&back);
    drop(run);
    same(&w, "the copy, started", &was, &is);
    assert!(!turned(&back) && may_go_back(&back));
    let _ = std::fs::remove_dir_all(&d);
}

/// Turned back into one piece it is the same world with everything done since, for the builds from before to go on with;
/// and once more into blocks, when its operator has taken the first turn's copy away.
#[test]
fn i10197_a_turned_world_is_turned_back_and_keeps_what_was_done_since() {
    let (d, w, actor) = world("turnback");
    let refused = ask_for(&w, Form::OnePiece);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("tiles.in-one-piece"));
    assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned);
    let mut e = Edits {
        w: &w,
        actor,
        sequence: 100,
        planned: 0,
    };
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let dug = e.rows(vec![row(5, 9), row(63, 9)]);
    e.done(&mut world, dug);
    e.done(
        &mut world,
        Asked::Batch(vec![wall(&w, -34 * M, 30 * M)], None),
    );
    drop((s, world));
    let was = state(&w);
    assert!(turned(&w) && !may_go_back(&w));

    assert_eq!(turn(&d, &w, Form::OnePiece).state, Is::Turned);
    assert!(!turned(&w) && may_go_back(&w));
    same(&w, "turned back", &was, &state(&w));
    let copy = tiles::kept(&w.dir);
    assert!(copy.is_some(), "the first turn's copy stays");
    // It goes on in one piece.
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let dug = e.rows(vec![row(6, 9)]);
    e.done(&mut world, dug);
    e.done(&mut world, Asked::Undo);
    drop((s, world));
    same(&w, "turned back and gone on", &was, &state(&w));
    assert!(!turned(&w) && may_go_back(&w) && step(&w) == Some(Is::Turned));

    let there = ask(&w);
    assert!(!there.status.success());
    assert!(String::from_utf8_lossy(&there.stderr).contains("tiles.copy-there"));
    assert_eq!(step(&w), Some(Is::Turned), "nothing was asked");
    assert!(!turned(&w) && may_go_back(&w));
    std::fs::remove_dir_all(w.dir.join(KEPT)).unwrap();
    assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned);
    assert!(turned(&w) && !may_go_back(&w));
    same(&w, "turned a second time", &was, &state(&w));
    let _ = std::fs::remove_dir_all(&d);
}

/// Tiles that one record cannot hold are not turned back, and it is said how many have to go; nothing changes.
#[test]
fn i10197_a_ground_too_large_for_one_piece_is_not_turned_back() {
    let (d, w, actor) = world("turnlarge");
    assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned);
    let mut e = Edits {
        w: &w,
        actor,
        sequence: 100,
        planned: 0,
    };
    let (s, mut world) = up(&w, &d.join("s"), &[]);
    let land = |k: u64| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(1),
            Value::Bytes(vec![7; 65_000]),
        ])
    };
    for of in 0..32 {
        let rows = (0..8).map(|k| land(of * 8 + k)).collect();
        let laid = e.rows(rows);
        e.done(&mut world, laid);
    }
    drop((s, world));
    let was = state(&w);
    let done = turn(&d, &w, Form::OnePiece);
    assert_eq!(done.state, Is::Refused);
    assert!(done.said.starts_with("tiles.too-large"), "{}", done.said);
    assert!(turned(&w) && !may_go_back(&w));
    same(&w, "too large", &was, &state(&w));
    let _ = std::fs::remove_dir_all(&d);
}

/// The process ended at each point of the step: the next start serves the same world, turned where its log says so and
/// as it was everywhere else, and does not try again by itself.
#[test]
fn i10197_a_turn_cut_off_anywhere_leaves_the_world_whole() {
    let (d, w, _) = world("turncut");
    cut_off(
        &d,
        &w,
        Form::Blocks,
        &["begun", "copying", "copied", "tried", "written"],
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// The same of the turn back.
#[test]
fn i10197_a_turn_back_cut_off_anywhere_leaves_the_world_whole() {
    let (d, w, _) = world("backcut");
    assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned);
    cut_off(
        &d,
        &w,
        Form::OnePiece,
        &["begun", "copied", "tried", "written"],
    );
    let _ = std::fs::remove_dir_all(&d);
}

fn cut_off(d: &Path, w: &Seeded, into: Form, before: &[&str]) {
    let was = state(w);
    assert!(ask_for(w, into).status.success());
    let to = into == Form::Blocks;
    let points = before.iter().map(|p| (*p, false));
    for (point, done) in points.chain([("logged", true), ("on-disk", true)]) {
        let t = twin(d, w, point);
        let stop = format!("stop:{point}");
        let envs = [("WORLDD_TEST_TURN", stop.as_str())];
        let mut s = serve_by(this_build(), &t, &d.join("s"), None, &[], &envs);
        let end = Instant::now() + Duration::from_secs(60);
        while s.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < end, "{point}: it ends there");
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(s);
        println!("{point}: left {:?}", step(&t));
        same(w, point, &was, &state(&t));
        assert_eq!(turned(&t) == to, done, "{point}: what the log says");
        assert!(
            !may_go_back(&t) || !turned(&t),
            "{point}: a build from before cannot read it"
        );
        let up_again = up(&t, &d.join("s"), &[]);
        let is = ended(&t);
        drop(up_again);
        println!("{point}: then {:?}: {}", is.state, is.said);
        assert_eq!(is.state == Is::Turned, done, "{point}");
        assert_eq!(turned(&t) == to, done, "{point}: not tried again");
        assert_eq!(may_go_back(&t), !turned(&t), "{point}");
        let copy = tiles::kept(&t.dir).is_some();
        assert_eq!(copy, done || !to, "{point}: the copy");
        same(w, point, &was, &state(&t));
        if !done {
            // Asked again, it is done.
            assert!(ask_for(&t, into).status.success(), "{point}");
            let up = up(&t, &d.join("s"), &[]);
            assert_eq!(ended(&t).state, Is::Turned, "{point}");
            drop(up);
            assert_eq!(turned(&t), to, "{point}");
            same(w, point, &was, &state(&t));
        }
        std::fs::remove_dir_all(&t.dir).unwrap();
    }
}

/// Whether the newest checkpoint of `w` is in blocks, which no build from before starts from.
fn newest_in_blocks(w: &Seeded) -> bool {
    let newest = sim::checkpoint::restore(&w.dir.join("checkpoints")).unwrap();
    newest.expect("a checkpoint").tree.cuts_fields()
}

/// Cut off once the entry that turns it back is on the disk and before a checkpoint in one piece is, the world is said to
/// be turned back, by which a rollback is allowed, only when such a checkpoint is there: where the disk takes it, where it
/// takes none, and where the folder came back from a store without its step.
#[test]
fn i10197_a_turn_back_is_said_only_with_its_checkpoint_on_the_disk() {
    use std::os::unix::fs::PermissionsExt as _;
    let (d, w, _) = world("backword");
    assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned);
    assert!(ask_for(&w, Form::OnePiece).status.success());
    let envs = [("WORLDD_TEST_TURN", "stop:logged")];
    let mut s = serve_by(this_build(), &w, &d.join("s"), None, &[], &envs);
    let end = Instant::now() + Duration::from_secs(60);
    while s.child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "it ends there");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(s);
    assert!(!turned(&w) && newest_in_blocks(&w) && !may_go_back(&w));
    for how in ["goes", "full", "from a store"] {
        let t = twin(&d, &w, how);
        let checkpoints = t.dir.join("checkpoints");
        let writes = |mode| {
            let to = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&checkpoints, to).unwrap();
        };
        if how == "full" {
            writes(0o555);
            let s = serve_by(this_build(), &t, &d.join("s"), None, &[], &[]);
            let end = Instant::now() + Duration::from_secs(8);
            while Instant::now() < end {
                assert!(!may_go_back(&t), "{how}: {:?}", step(&t));
                std::thread::sleep(Duration::from_millis(20));
            }
            drop(s);
            assert_eq!(step(&t), Some(Is::Turning), "{how}");
            assert!(newest_in_blocks(&t), "{how}: it took none");
            writes(0o755);
        }
        if how == "from a store" {
            std::fs::remove_file(t.dir.join(tiles::STEP)).unwrap();
        }
        let s = serve_by(this_build(), &t, &d.join("s"), None, &[], &[]);
        s.line("listening ", 60);
        let end = Instant::now() + Duration::from_secs(60);
        while !may_go_back(&t) {
            assert!(Instant::now() < end, "{how}: {:?}", step(&t));
        }
        assert!(!newest_in_blocks(&t), "{how}: said before it was there");
        drop(s);
        let is = Step::read(&t.dir).unwrap().unwrap();
        println!("{how}: {}", is.said);
        assert_eq!((is.into, is.state), (Form::OnePiece, Is::Turned), "{how}");
        same(&w, how, &state(&w), &state(&t));
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// What fails before the word is written, a disk with no room among it, leaves the world serving as it was; and an ask
/// for another world, or for another build, is no other's to carry out.
#[test]
fn i10197_a_turn_that_cannot_be_done_is_refused_and_the_world_serves_as_it_was() {
    let (d, w, _) = world("turnno");
    let was = state(&w);
    assert!(ask(&w).status.success());
    for point in ["begun", "copying", "copied", "tried"] {
        let t = twin(&d, &w, point);
        let fail = format!("fail:{point}");
        let up = up(&t, &d.join("s"), &[("WORLDD_TEST_TURN", &fail)]);
        let is = ended(&t);
        println!("{point}: {}", is.said);
        assert_eq!(is.state, Is::Refused, "{point}");
        assert!(is.said.contains("the world is as it was"), "{}", is.said);
        drop(up);
        assert!(!turned(&t) && may_go_back(&t), "{point}");
        assert!(tiles::kept(&t.dir).is_none(), "{point}");
        same(&w, point, &was, &state(&t));
        std::fs::remove_dir_all(&t.dir).unwrap();
    }
    let asked = Step::read(&w.dir).unwrap().unwrap();
    // A build with no launcher names itself as a pin does: a deploy's rehearsal is asked by the pin and has no launcher.
    let pin = supervisor::build_hash(&std::fs::read(this_build()).unwrap());
    assert_eq!(asked.build, replica::encode::to_hex(&pin));
    let others = [
        (
            "another world's",
            Step::asked(Form::Blocks, "0-0-1", &asked.build),
        ),
        (
            "another build's",
            Step::asked(Form::Blocks, &asked.world, "00"),
        ),
    ];
    for (what, other) in others {
        let t = twin(&d, &w, "other");
        other.write(&t.dir).unwrap();
        let (s, _) = up(&t, &d.join("s"), &[]);
        std::thread::sleep(Duration::from_secs(2));
        drop(s);
        assert_eq!(Step::read(&t.dir).unwrap().unwrap(), other, "{what}");
        assert!(!turned(&t) && may_go_back(&t), "{what}");
        same(&w, what, &was, &state(&t));
        std::fs::remove_dir_all(&t.dir).unwrap();
    }
    // A copy an earlier step left stays, and is not written over.
    let t = twin(&d, &w, "there");
    std::fs::create_dir(t.dir.join(KEPT)).unwrap();
    std::fs::write(t.dir.join(KEPT).join("mine"), "x").unwrap();
    let (s, _) = up(&t, &d.join("s"), &[]);
    let is = ended(&t);
    assert!(is.said.starts_with("tiles.copy-there"), "{}", is.said);
    drop(s);
    assert!(t.dir.join(KEPT).join("mine").exists());
    assert!(!turned(&t) && may_go_back(&t));
    // Nor is it asked for by hand beside one, and what was said last stands.
    let there = ask(&t);
    assert!(!there.status.success());
    assert!(String::from_utf8_lossy(&there.stderr).contains("tiles.copy-there"));
    assert_eq!(Step::read(&t.dir).unwrap(), Some(is));
    let _ = std::fs::remove_dir_all(&d);
}

// ---- Trial, never merged: the power goes. The world lies on a file system of its own ($RDT_MNT), which is shut without
// writing what it still holds in memory (EXT4_IOC_SHUTDOWN, no log flush), mounted again and looked at.
fn sudo(what: &str) -> bool {
    Command::new("sudo").args(["bash", "-c", what]).status().unwrap().success()
}

/// Cuts the power to $RDT_MNT when the process `pid` ends, or after `ms`; then ends `pid` and mounts the disk again.
fn cut_power(s: Served, ms: Option<u64>) {
    let mnt = std::env::var("RDT_MNT").unwrap();
    let pid = s.child.id();
    let arg = ms.map_or("-".to_owned(), |m| m.to_string());
    assert!(sudo(&format!("python3 $PWD/../../../rdt-cut.py {mnt} {pid} {arg}")), "the cut");
    drop(s);
    let img = std::env::var("RDT_IMG").unwrap();
    let mut out = false;
    for _ in 0..50 {
        if sudo(&format!("umount {mnt} 2>/dev/null")) { out = true; break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(out, "umount");
    assert!(sudo(&format!("mount -o loop {img} {mnt}")), "mount");
}

fn after_power(d: &Path, w: &Seeded, t: &Seeded, into: Form, was: &State, what: &str) -> &'static str {
    let to = into == Form::Blocks;
    let left = Step::read(&t.dir).unwrap().expect("a step");
    let (log_says, newest) = (turned(t), newest_in_blocks(t));
    println!("POWER {into:?} {what}: left {:?}, log says blocks {log_says}, newest checkpoint in blocks {newest}, may go back {}, copy {:?}", left.state, may_go_back(t), tiles::kept(&t.dir).map(|k| k.record));
    same(w, what, was, &state(t));
    assert!(!may_go_back(t) || (!log_says && !newest), "{what}: a build from before cannot read it");
    if to && log_says {
        assert!(tiles::kept(&t.dir).is_some(), "{what}: the copy is whole");
        // The copy holds no views: the test reads it with those of the world it was taken from.
        let copy = twin(d, w, "copy");
        for n in ["log", "checkpoints"] {
            let (from, to) = (t.dir.join(KEPT).join(n), copy.dir.join(n));
            if !from.exists() { println!("POWER {what}: the copy has no {n}"); continue; }
            let _ = std::fs::remove_dir_all(&to); let _ = std::fs::remove_file(&to);
            assert!(Command::new("cp").arg("-R").arg(&from).arg(&to).status().unwrap().success());
        }
        same(w, "the copy", was, &state(&copy));
        std::fs::remove_dir_all(&copy.dir).unwrap();
    }
    let run = up(t, &d.join("s"), &[]);
    let is = ended(t);
    drop(run);
    println!("POWER {into:?} {what}: then {:?}: {}", is.state, is.said.chars().take(90).collect::<String>());
    same(w, what, was, &state(t));
    assert_eq!(turned(t), log_says, "{what}: not tried again by itself");
    assert_eq!(is.state == Is::Turned, log_says == to, "{what}");
    assert_eq!(may_go_back(t), !turned(t), "{what}");
    assert!(!may_go_back(t) || !newest_in_blocks(t), "{what}");
    if log_says != to {
        assert!(ask_for(t, into).status.success(), "{what}: asked again");
        let run = up(t, &d.join("s"), &[]);
        assert_eq!(ended(t).state, Is::Turned, "{what}: asked again");
        drop(run);
        assert_eq!(turned(t), to, "{what}");
        same(w, what, was, &state(t));
        return "as it was";
    }
    "turned"
}

fn power(tag: &str, into: Form) {
    let (d, w, _) = world(tag);
    if into == Form::OnePiece { assert_eq!(turn(&d, &w, Form::Blocks).state, Is::Turned); }
    let was = state(&w);
    assert!(ask_for(&w, into).status.success());
    let mnt = PathBuf::from(std::env::var("RDT_MNT").unwrap());
    let mut ends: BTreeMap<&str, u32> = BTreeMap::new();
    let points = ["begun", "copying", "copied", "tried", "written", "logged", "on-disk"];
    let mut cuts: Vec<(String, Option<&str>, Option<u64>)> = points.iter().filter(|p| into == Form::Blocks || !["copying", "copied", "tried"].contains(*p))
        .map(|p| ((*p).to_owned(), Some(*p), None)).collect();
    let each: usize = std::env::var("RDT_EACH").unwrap().parse().unwrap();
    let to: u64 = std::env::var("RDT_TO").unwrap().parse().unwrap();
    for ms in (0..to).step_by(each) { cuts.push((format!("after {ms} ms"), None, Some(ms))); }
    for (what, at, ms) in cuts {
        let t = twin(&mnt, &w, "t");
        assert!(sudo("sync"));
        let stop = at.map(|p| format!("stop:{p}"));
        let envs: Vec<(&str, &str)> = stop.iter().map(|s| ("WORLDD_TEST_TURN", s.as_str())).collect();
        let s = serve_by(this_build(), &t, &d.join("s"), None, &[], &envs);
        cut_power(s, ms);
        // A cut before the start read the ask: nothing to compare but the ask itself.
        if Step::read(&t.dir).unwrap().expect("a step").state == Is::Asked {
            println!("POWER {into:?} {what}: still asked");
            same(&w, &what, &was, &state(&t));
            *ends.entry("still asked").or_insert(0) += 1;
        } else {
            *ends.entry(after_power(&d, &w, &t, into, &was, &what)).or_insert(0) += 1;
        }
        std::fs::remove_dir_all(&t.dir).unwrap();
    }
    println!("POWER {into:?}: every cut: {ends:?}");
}

#[test]
fn rdt_power_into_blocks() { power("pwin", Form::Blocks); }

#[test]
fn rdt_power_into_one_piece() { power("pwback", Form::OnePiece); }
