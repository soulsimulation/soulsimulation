//! A world moved to a new build, back to the one before it, and forward again, with the real builds and the real
//! `deploy`: does it start each time, does every thing stand where it stood, do Souls go on, does its history go on?
//!
//! `v2/tools/ops/tests/there-and-back.sh` builds both builds and runs this; by itself it is ignored. What it reads:
//! `THERE_OLD` and `THERE_NEW` (each a `worldd`), `THERE_OLD_KINDS` and `THERE_NEW_KINDS` (each build's `content/kinds`),
//! `THERE_BIN` (the folder of `deploy` and `supervisor`) and `THERE_OUT` (a short, empty folder for the worlds).
//!
//! The world runs as on a machine: the folders of `$WORLDS_ROOT`, a pin in the store, `supervisor launch`, and the
//! store is the local S3 stand-in, so the shipper and the archiver are on. A small `systemctl` plays the service manager.
//! Each question prints one `ASK` line, and the test fails at its end if one was answered no. A `NOT ASKED` line names what
//! this run leaves open, a `SEEN` line decides nothing.
#![allow(clippy::disallowed_methods, dead_code)]

include!("landing_stranger/support.rs");
include!("landing_stranger/positions.rs");

use directoryd::directory::stand_in::{KEY_ID, StandIn};
use replica::effects::State;
use replica::encode::to_hex;

const SYSTEMCTL: &str = r#"#!/usr/bin/env bash
# The service manager's part for one world: stop by SIGTERM, start by the launcher, and whether it still runs.
set -u
dir=$UNIT_DIR
runs() { [ -f "$dir/pid" ] && kill -0 "$(cat "$dir/pid")" 2> /dev/null; }
stop() {
  runs || return 0
  kill "$(cat "$dir/pid")"
  for _ in $(seq 300); do runs || { echo "unit: stopped" >> "$dir/log"; return 0; }; sleep 0.1; done
  echo "unit: did not stop in 30 s: killed" >> "$dir/log"
  kill -9 "$(cat "$dir/pid")"
}
# With UNIT_RAW the build THERE_CUTTER itself with those arguments beside its folder's, as the launcher would start it.
start() {
  local n=${1#worldd@} run
  n=${n%.service}
  rm -f "$dir/pid" "$dir/status"
  echo "unit: start" >> "$dir/log"
  run=("$THERE_BIN/supervisor" launch "$n")
  # shellcheck disable=SC2206 # words are meant
  [ -z "${UNIT_RAW:-}" ] || run=(env "WORLDD_BUILD=$UNIT_RAW_BUILD" "$THERE_CUTTER" serve --dir "$WORLDS_ROOT/worlds/$n" $UNIT_RAW)
  WORLDD_SOCKET=$WORLDS_ROOT/../run/$n.sock UNIT_DIR=$dir setsid bash -c \
    '"$@" < /dev/null & echo $! > "$UNIT_DIR/pid"; s=0; wait $! || s=$?; echo "$s" > "$UNIT_DIR/status"' _ "${run[@]}" \
    >> "$dir/log" 2>&1 < /dev/null &
  for _ in $(seq 500); do [ -s "$dir/pid" ] && return 0; sleep 0.01; done
}
# The log as the stopped world left it, before the next start writes to it.
left() {
  local n=${1#worldd@}
  rm -rf "${dir:?}/stopped"
  mkdir -p "$dir/stopped"
  cp "$WORLDS_ROOT/worlds/${n%.service}/"log* "$dir/stopped/" 2> /dev/null || true
}
case $1 in
  restart) stop; left "${*: -1}"; start "${*: -1}" ;;
  start) runs || start "${*: -1}" ;;
  stop) stop ;;
  is-active) runs ;;
  show)
    case "$*" in
      *NRestarts*) if runs; then echo 0; else echo 1; fi ;;
      *) if runs; then echo ActiveState=active; echo ExecMainStatus=0
         else echo ActiveState=inactive; echo "ExecMainStatus=$(cat "$dir/status" 2> /dev/null || echo 0)"; fi ;;
    esac ;;
esac
"#;

fn given(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")))
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let at = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_all(&p, &at);
        } else {
            std::fs::copy(&p, &at).unwrap();
        }
    }
}

/// A two-grip load with no roles (`landing_stranger.rs`'s).
fn crate_entry() -> json::Value {
    json::parse(
        r#"{
      "format":"souls-entry/1", "kind":"test:crate", "owner":"thing",
      "points": {
        "left":{"role":"grip","at_mm":[0,300,-1000]},
        "middle":{"role":"grip","at_mm":[0,300,0]},
        "right":{"role":"grip","at_mm":[0,300,1000]}
      },
      "geometry":{"bounds_mm":[600,600,2000],"solids_mm":[[0,0,300,1000,0,0,600]]},
      "motion":{"how":"two_hands"}, "loose":{"ever":true}
    }"#,
    )
    .unwrap()
}

/// A thing of the world: its name, its kind (`crate`, a wall's own, else one of the library's) and its middle, mm.
struct Thing {
    id: String,
    kind: String,
    at: [i64; 2],
    solids: String,
}

fn thing(id: &str, kind: &str, at: [i64; 2]) -> Thing {
    let solids = match kind {
        "crate" => "[[0,0,300,1000,0,0,600,5,0]]",
        "chest" => "[[0,0,420,220,0,0,480,5,0]]",
        "bowl" => "[[0,0,80,80,0,0,60,0,0]]",
        _ => "[]",
    };
    Thing {
        id: id.into(),
        kind: kind.into(),
        at,
        solids: solids.into(),
    }
}

/// The pen `landing_stranger.rs` holds a load in: no place beside to put it down, a gap where each Soul comes in. Its
/// walls about the load at `at`, mm, their entries written to `entries`.
fn pen(entries: &Path, at: [i64; 2]) -> Vec<Thing> {
    let [back, front] = sim::activity::carry::Load::of(&crate_entry())
        .unwrap()
        .places()
        .map(|v| v / 1000);
    let r = sim::ground::HUMAN_RADIUS;
    let (lo, hi, g) = (back - (r + 600), front + (r + 600), (2 * r + 400) / 2);
    let side = |x: i64, a: i64, b: i64| ([x, (a + b) / 2], [50, (b - a) / 2]);
    [
        ("east", side(600, lo, hi)),
        ("west_a", side(-600, lo, back - g)),
        ("west_b", side(-600, back + g, -g)),
        ("west_c", side(-600, g, front - g)),
        ("west_d", side(-600, front + g, hi)),
        ("end_back", ([0, lo - 50], [650, 50])),
        ("end_front", ([0, hi + 50], [650, 50])),
    ]
    .map(|(name, ([x, z], [hx, hz]))| {
        let entry = format!(
            r#"{{"format":"souls-entry/1","kind":"test:{name}","owner":"thing","geometry":{{"bounds_mm":[{},2000,{}],"solids_mm":[[0,0,{hx},{hz},0,0,2000]]}}}}"#,
            2 * hx,
            2 * hz
        );
        std::fs::write(entries.join(format!("{name}.json")), entry).unwrap();
        Thing {
            id: name.into(),
            kind: name.into(),
            at: [at[0] + x, at[1] + z],
            solids: format!("[[0,0,{hx},{hz},0,0,2000,5,0]]"),
        }
    })
    .into()
}

/// N2's test world with `things` on its open ground.
fn facts(things: &[Thing], entries: &Path) -> String {
    let own = |k: &str| entries.join(format!("{k}.json")).is_file();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", json::Value::Arr(a)) => {
                let kinds: std::collections::BTreeSet<&str> =
                    things.iter().map(|t| t.kind.as_str()).collect();
                for k in kinds {
                    let space = if own(k) { "test" } else { "core" };
                    let r = format!("{space}-{k}@1");
                    let hash = to_hex(&replica::ids::sha256(r.as_bytes()));
                    a.push(
                        json::parse(&format!(
                            r#"{{"ref":"{r}","hash":"{hash}","name":"{space}:{k}","form":"point"}}"#
                        ))
                        .unwrap(),
                    );
                }
            }
            ("things", json::Value::Arr(a)) => {
                for Thing {
                    id,
                    kind,
                    at: [x, z],
                    solids,
                } in things
                {
                    let r = format!("{}-{kind}@1", if own(kind) { "test" } else { "core" });
                    a.push(
                        json::parse(&format!(
                            r#"{{"id":"{id}","ref":"{r}","def":"{r}","parent":null,"pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"{id}","solids":{solids}}}"#
                        ))
                        .unwrap(),
                    );
                }
            }
            _ => {}
        }
    }
    f.to_json()
}

/// One world on its own machine, its Souls and the answers so far.
struct Place {
    base: PathBuf,
    name: String,
    w: Seeded,
    socket: PathBuf,
    hands: Vec<Hand>,
    nodes: BTreeMap<String, Id>,
    stand_in: StandIn,
    old: String,
    new: String,
    /// Each moment the archive is asked for: its stage, its world time and what stood in public.
    moments: Vec<(String, i64, BTreeMap<String, String>)>,
    /// What is asked from now on is said and decides nothing: a scene whose answers are compared by eye.
    only_seen: bool,
    /// Its ground is in one piece, and large.
    whole: bool,
    /// Souls whose bodies are under way when the world stops: not asked whether they stand where they stood.
    moving: Vec<usize>,
    no: Vec<String>,
    /// The build it was seeded by.
    first: String,
    /// Each Soul's last sequence, crew and intent while no Soul is connected.
    away: Vec<(u64, Option<Id>, Vec<u8>)>,
    /// Every record of its log by number, those a cut gave back among them as they were read before it.
    kept: std::cell::RefCell<BTreeMap<u64, Vec<u8>>>,
    /// Records read before that a later look found gone or different: none, or the log did not go on.
    lost: std::cell::RefCell<Vec<String>>,
    /// The build THERE_CUTTER by itself with these arguments, in place of the launcher.
    raw: String,
    /// Its starts let it sleep, through this alarm daemon.
    alarms: Option<Child>,
    /// The log is read here in place of the world's folder.
    log_at: std::cell::RefCell<Option<PathBuf>>,
    /// By build, the entries its world had when that build seeded it or had just been given it: repaired against the
    /// world's facts, so not always its library's own.
    given: std::cell::RefCell<BTreeMap<String, Vec<Entries>>>,
}

/// Entries by kind: each one's text, written the same way.
type Entries = BTreeMap<String, Vec<String>>;

fn entries_in(dirs: &[PathBuf]) -> Entries {
    let mut all = Entries::new();
    let mut stack = dirs.to_vec();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            if let Ok(v) = json::parse(&text)
                && let Some(kind) = v.get("kind").and_then(json::Value::str)
            {
                all.entry(kind.to_owned()).or_default().push(v.to_json());
            }
        }
    }
    all
}

/// How many of the kinds `left` names are of the earlier build's library.
fn own_among(left: &BTreeMap<String, String>) -> usize {
    use replica::world_model::plain;
    let own = entries_in(&[given("THERE_OLD_KINDS")]);
    left.keys().filter(|k| own.keys().any(|o| plain(o) == k.as_str())).count()
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = self.systemctl(&["stop"]).status();
        if let Some(mut a) = self.alarms.take() {
            let _ = a.kill();
            let _ = a.wait();
        }
    }
}

impl Place {
    /// The world seeded by the old build from `library` (a folder of entries), `short` Souls 700 mm high.
    fn new(tag: &str, library: &Path, things: &[Thing], souls: u64, short: &[usize]) -> Place {
        // Made by THERE_MAKER, served by the older build from its first start on.
        let mut p = Place::seeded("THERE_MAKER", tag, library, things, souls, short);
        let old = p.old.clone();
        p.now_given(&old);
        p.switched(|p| {
            p.pin(&old);
            true
        });
        p.first = old;
        p
    }

    /// The same, seeded by the build that `first` names.
    fn seeded(
        first: &str,
        tag: &str,
        library: &Path,
        things: &[Thing],
        souls: u64,
        short: &[usize],
    ) -> Place {
        let base = given("THERE_OUT").join(tag);
        for d in [
            "m/builds",
            "m/worlds",
            "m/cache",
            "m/health",
            "m/deploys",
            "m/rehearsals",
            "run",
            "unit",
            "bin",
        ] {
            std::fs::create_dir_all(base.join(d)).unwrap();
        }
        let base = base.canonicalize().unwrap();
        std::fs::write(base.join("backup.key"), "a test passphrase, never production's\n").unwrap();
        let ctl = base.join("bin/systemctl");
        std::fs::write(&ctl, SYSTEMCTL).unwrap();
        let mode = <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
        std::fs::set_permissions(&ctl, mode).unwrap();
        let [old, new, seeder] = ["THERE_OLD", "THERE_NEW", first].map(|k| {
            let bytes = std::fs::read(given(k)).unwrap();
            let hash = supervisor::build_hash(&bytes);
            let at = supervisor::build_path(&base.join("m"), &hash);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::copy(given(k), &at).unwrap();
            to_hex(&hash)
        });
        let text = with_ground(facts(things, library), tag);
        let path = base.join("facts.json");
        std::fs::write(&path, &text).unwrap();
        let im = import_eden::load(&text).expect("the facts load");
        let seeded = base.join("seeded");
        let out = Command::new(given(first))
            .args(["seed", "--facts"])
            .arg(&path)
            .arg("--dir")
            .arg(&seeded)
            .arg("--entries")
            .arg(library)
            .args(["--souls", &souls.to_string(), "--at", "-42,32"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if !short.is_empty() {
            shorten(&seeded, short);
        }
        let meta = std::fs::read_to_string(seeded.join("world.json")).unwrap();
        let meta = json::parse(&meta).unwrap();
        let said = |k: &str| meta.get(k).and_then(json::Value::str).unwrap().to_owned();
        let name = said("name");
        let scope: [u8; 16] = from_hex(&said("souls_scope")).unwrap().try_into().unwrap();
        let dir = base.join("m/worlds").join(&name);
        std::fs::rename(&seeded, &dir).unwrap();
        let mut p = Place {
            socket: base.join("run").join(format!("{name}.sock")),
            w: Seeded {
                dir,
                souls: (1..=souls)
                    .map(|c| Id::new(Scope(scope), c).unwrap())
                    .collect(),
                root: im.nodes["world"],
                ground: im.nodes["ground"],
            },
            nodes: im.nodes.into_iter().collect(),
            base,
            name,
            hands: Vec::new(),
            stand_in: StandIn::start(100).expect("the store"),
            old,
            new,
            moments: Vec::new(),
            only_seen: false,
            whole: false,
            moving: Vec::new(),
            no: Vec::new(),
            first: seeder.clone(),
            away: Vec::new(),
            kept: std::cell::RefCell::default(),
            lost: std::cell::RefCell::default(),
            raw: String::new(),
            alarms: None,
            log_at: std::cell::RefCell::default(),
            given: std::cell::RefCell::default(),
        };
        p.now_given(&seeder);
        p.pin(&seeder);
        p.hands = p.connect(vec![0; souls as usize]);
        p
    }

    fn env<'a>(&self, c: &'a mut Command) -> &'a mut Command {
        let path = std::env::var("PATH").unwrap_or_default();
        c.env("PATH", format!("{}:{path}", self.base.join("bin").display()))
            .env("WORLDS_ROOT", self.base.join("m"))
            .env("UNIT_DIR", self.base.join("unit"))
            .env("DIRECTORY_STORE_URL", self.stand_in.url("souls"))
            .env("AWS_ACCESS_KEY_ID", KEY_ID)
            .env("AWS_SECRET_ACCESS_KEY", "stand-in")
            .env("WORLDD_MACHINE", "one")
            .env("BRAIN_MODE", "fake")
            .env("SOULS_SLEEP", if self.alarms.is_some() { "1" } else { "0" })
            .env("SOULS_BACKUP_URL", self.stand_in.url("backups"))
            .env("SOULS_BACKUP_KEY_FILE", self.base.join("backup.key"))
            .env("SOULS_BACKUP_SHIP_S", "2")
            .env("UNIT_RAW", &self.raw)
            .env("UNIT_RAW_BUILD", if self.raw.is_empty() { "" } else { "cutter" })
    }

    fn systemctl(&self, args: &[&str]) -> Command {
        let mut c = Command::new(self.base.join("bin/systemctl"));
        self.env(&mut c).args(args);
        c
    }

    /// Runs `program` with the machine's environment and prints what it says.
    fn run(&self, program: &Path, args: &[&str]) -> (bool, String) {
        let mut c = Command::new(program);
        let out = self.env(&mut c).args(args).output().unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // Lines about single entries are counted, not shown.
        let (single, shown): (Vec<&str>, Vec<&str>) =
            said.lines().partition(|l| l.contains("entries") || l.contains("put back"));
        println!(
            "$ {} {}\n{}\n({} lines about entries)\n[{}]",
            program.file_name().unwrap().to_string_lossy(),
            args.join(" ").replace(&self.name, "<world>"),
            shown.join("\n"),
            single.len(),
            out.status
        );
        (out.status.success(), said)
    }

    /// The world on `build` by its pin alone: its entries stay as they are.
    fn pin(&self, build: &str) {
        let bin = given("THERE_BIN").join("supervisor");
        let (ok, said) = self.run(&bin, &["pin", &self.name, build]);
        assert!(ok, "pinned: {said}");
        let unit = format!("worldd@{}.service", self.name);
        assert!(
            self.systemctl(&["restart", &unit])
                .status()
                .unwrap()
                .success()
        );
        let mut s = connect_socket(&self.socket);
        let _ = s.flush();
    }

    /// No Soul is connected from here on ([`Place::take_up`]).
    fn let_go(&mut self) {
        if !self.hands.is_empty() {
            let hands = self.hands.drain(..);
            self.away = hands.map(|h| (h.sequence, h.crew, h.last)).collect();
        }
    }

    /// Every Soul is connected again to the world that runs now.
    fn take_up(&mut self) {
        let away = std::mem::take(&mut self.away);
        self.hands = self.connect(away.iter().map(|o| o.0).collect());
        for (h, (_, crew, last)) in self.hands.iter_mut().zip(away) {
            (h.crew, h.last) = (crew, last);
        }
    }

    /// Each Soul's connection to the running world, its intents numbered on from `sequences`.
    fn connect(&self, sequences: Vec<u64>) -> Vec<Hand> {
        self.w
            .souls
            .iter()
            .zip(sequences)
            .map(|(s, sequence)| Hand {
                sequence,
                ..Hand::new(&self.socket, &self.w, *s)
            })
            .collect()
    }

    /// Runs `switch`, and connects every Soul again.
    fn switched(&mut self, switch: impl FnOnce(&Place) -> bool) -> bool {
        self.let_go();
        let ok = switch(self);
        self.take_up();
        ok
    }

    /// Whether the world that serves now says it is `build`, by the hash of the program it runs.
    fn answers(&mut self, stage: &str, build: &str) {
        let last = || {
            let log = std::fs::read_to_string(self.base.join("unit/log")).unwrap_or_default();
            let said = log.lines().rev().find_map(|l| l.strip_prefix("build: "));
            said.unwrap_or("nothing").trim().to_owned()
        };
        // It says so just after it listens.
        let until = Instant::now() + Duration::from_secs(10);
        let mut said = last();
        while said != build && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(200));
            said = last();
        }
        self.ask(
            &format!("{stage}: the build that answers is {build}"),
            said == build,
            said,
        );
        self.pinned_to(stage, build);
    }

    /// Whether the world's pin names `build`: what its next start runs.
    fn pinned_to(&mut self, stage: &str, build: &str) {
        let mut c = Command::new(given("THERE_BIN").join("deploy"));
        let out = self.env(&mut c).arg("pinned").arg(&self.name).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        self.ask(&format!("{stage}: its pin names that build"), said == build, said);
    }

    /// The world started once more, as its machine would: the same build answers and all stands.
    fn once_more(&mut self, stage: &str, build: &str, hands: &[Id], held: Option<(usize, Id, &str)>) {
        let stage = format!("{stage}, started again");
        let before = self.seen_still();
        let ok = self.switched(Place::restart);
        self.arrived(&stage, build, ok, &before, hands);
        if let Some((front, crew, load)) = held {
            self.holds_on(&stage, front, crew, load);
        }
    }

    /// The entries the world has now are `build`'s for it.
    fn now_given(&self, build: &str) {
        let has = entries_in(&[self.w.dir.join("entries")]);
        self.given.borrow_mut().entry(build.to_owned()).or_default().push(has);
    }

    /// After a way back: each entry of the world's folder is one of the two builds' own, from its library or as the
    /// world was given it. How many are still the new build's is only said: an entry the earlier build reads stays.
    fn entries_after_the_way_back(&mut self, stage: &str) {
        let of = |build: &str, kinds: &str| {
            let mut all = self.given.borrow().get(build).cloned().unwrap_or_default();
            all.push(entries_in(&[given(kinds)]));
            all
        };
        let (old, new) = (of(&self.old, "THERE_OLD_KINDS"), of(&self.new, "THERE_NEW_KINDS"));
        let has = entries_in(&[self.w.dir.join("entries")]);
        let holds = |sets: &[Entries], k: &String, v: &String| {
            sets.iter().any(|m| m.get(k).is_some_and(|all| all.contains(v)))
        };
        let [mut changed, mut added, mut neither] = [0usize; 3];
        for (k, v) in has.iter().flat_map(|(k, all)| all.iter().map(move |v| (k, v))) {
            match (holds(&old, k, v), holds(&new, k, v)) {
                (true, _) => {}
                (false, true) if old.iter().any(|m| m.contains_key(k)) => changed += 1,
                (false, true) => added += 1,
                (false, false) => neither += 1,
            }
        }
        println!(
            "SEEN {stage}: of {} kinds {changed} changed and {added} added entries are still the new build's",
            has.len()
        );
        self.ask(
            &format!("{stage}: every entry is one of the two builds' own"),
            neither == 0 && has.len() > 20,
            (neither, has.len()),
        );
    }

    /// The way back gave the world entries of its own again: how many are another than in `moved`, the folder as the
    /// new build's move had left it.
    fn gives_back(&mut self, stage: &str, moved: &Entries) {
        let has = entries_in(&[self.w.dir.join("entries")]);
        let n = has.iter().filter(|(k, v)| moved.get(*k) != Some(*v)).count();
        self.ask(&format!("{stage}: the way back gives it entries of its own again"), n > 0, n);
    }

    /// How many kinds of its own library the earlier build leaves out, started on a copy of the world as it is now.
    fn left_out_of_a_copy(&self) -> Result<usize, String> {
        let old = supervisor::build_path(&self.base.join("m"), &from_hex(&self.old).unwrap());
        let scratch = self.base.join("m/rehearsals/ask");
        let left = supervisor::deploy::left_out(&old, &self.w.dir, &scratch, None, Duration::from_secs(120));
        let _ = std::fs::remove_dir_all(&scratch);
        left.map(|l| own_among(&l))
    }

    /// The same on the new build's entries, before the way back: with none here, [`Place::leaves_none_out`] proves
    /// nothing, so that is said as not asked.
    fn would_leave_out(&self, stage: &str) {
        let n = self.left_out_of_a_copy();
        println!("SEEN {stage}: of its own library the earlier build would leave out {n:?} kinds");
        if !n.is_ok_and(|n| n > 0) {
            println!("NOT ASKED {stage}: that the way back mends what the earlier build leaves out");
        }
    }

    /// The earlier build leaves out no kind of its own library: by its last start's words, and asked on a copy.
    fn leaves_none_out(&mut self, stage: &str) {
        let log = std::fs::read_to_string(self.base.join("unit/log")).unwrap_or_default();
        let last = log.rsplit("unit: start\n").next().unwrap_or_default();
        let said = own_among(&supervisor::deploy::left_out_said(last));
        let copy = self.left_out_of_a_copy();
        self.ask(
            &format!("{stage}: the build leaves out no kind of its own library"),
            said == 0 && last.contains("build: ") && copy == Ok(0),
            (said, copy),
        );
    }

    /// Forward to the new build, as a release moves a world: its entries staged, then `deploy`.
    fn forward(&mut self) -> bool {
        self.switched(|p| p.deployed("THERE_NEW", &p.new, &[]).0)
    }

    /// The entries of the build `which` names staged, then `deploy` to it, `hash`; whether both went well, and its words.
    fn deployed(&self, which: &str, hash: &str, more: &[&str]) -> (bool, String) {
        let dir = self.w.dir.display().to_string();
        let kinds = given(&format!("{which}_KINDS"));
        let stage = ["entries", "stage", "--dir", &dir, "--kinds", kinds.to_str().unwrap()];
        let (staged, _) = self.run(&given(which), &stage);
        let mut args = vec![self.name.as_str(), hash, "--window-s", "10"];
        args.extend(more);
        let (ok, said) = self.run(&given("THERE_BIN").join("deploy"), &args);
        if ok && said.lines().any(|l| l == "Kept" || l == "MovedAsleep") {
            self.now_given(hash);
        }
        (staged && ok, said)
    }

    fn back(&mut self) -> bool {
        self.switched(|p| p.rolled_back(&[]))
    }

    fn rolled_back(&self, more: &[&str]) -> bool {
        let kinds = given("THERE_OLD_KINDS");
        let kinds = kinds.to_str().unwrap();
        let mut args = vec![
            "rollback", &self.name, &self.old, "--from", &self.new, "--kinds", kinds,
        ];
        args.extend(more);
        self.run(&given("THERE_BIN").join("deploy"), &args).0
    }

    /// Every part of its log, by [`Place::kept`].
    fn parts(&self) -> Vec<replica::effects::Part> {
        self.keep();
        let kept = self.kept.borrow();
        let parts = kept.values().filter(|r| !sim::recorder::is_input(r));
        parts.map(|r| replica::effects::Part::read(r).unwrap()).collect()
    }

    /// Reads the log as it is now into [`Place::kept`], and the first record it still has; a cut that took a record
    /// never read here fails the test, and a record read before that is gone or differs is [`Place::lost`].
    fn keep(&self) -> u64 {
        let log = self.log_at.borrow().clone();
        let log = log.unwrap_or_else(|| self.w.dir.join("log"));
        let mut tries = 0;
        let found = loop {
            match sim::log::look(&log) {
                Ok(f) => break f,
                // A cut under way: its note and the log are two files.
                Err(e) if tries < 20 => {
                    println!("  the log is read again: {}: {}", e.name, e.detail);
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => panic!("the log: {}: {}", e.name, e.detail),
            }
        };
        let mut kept = self.kept.borrow_mut();
        let end = found.first + found.records.len() as u64;
        assert!(found.first <= kept.len() as u64, "a cut took records {}..{}", kept.len(), found.first);
        let gone = kept.split_off(&end);
        let mut lost = self.lost.borrow_mut();
        if let Some(from) = gone.keys().next() {
            lost.push(format!("records {from}..{} are gone", from + gone.len() as u64));
        }
        for (n, r) in (found.first..).zip(found.records) {
            if kept.get(&n).is_some_and(|was| *was != r) {
                lost.push(format!("record {n} is another"));
            }
            kept.insert(n, r);
        }
        found.first
    }

    /// The last row of `body` in the log.
    fn row(&self, body: Id) -> Option<Vec3> {
        self.parts().iter().rev().find_map(|p| match p.rest.get(&answers::BODIES) {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(worldd::bodies::read_row)
                .filter(|(b, _, _)| *b == body)
                .last()
                .map(|(_, pose, _)| pose.position),
            _ => None,
        })
    }

    /// The rows of `body` in the parts after the first `n`.
    fn rows_after(&self, n: usize, body: Id) -> Vec<Vec3> {
        let parts = self.parts();
        let rows = parts.iter().skip(n).filter_map(|p| match p.rest.get(&answers::BODIES) {
            Some(Value::Array(rows)) => Some(rows),
            _ => None,
        });
        rows.flatten()
            .filter_map(worldd::bodies::read_row)
            .filter(|(b, _, _)| *b == body)
            .map(|(_, pose, _)| pose.position)
            .collect()
    }

    /// The node of the kind `prefix` that these entries made.
    fn made(&self, entries: &[u64], prefix: &str) -> Id {
        use replica::effects::{Body, Change};
        let parts = self.parts();
        let effects = parts.iter().flat_map(|p| p.effects.iter());
        effects
            .filter(|e| entries.contains(&e.envelope.sequence))
            .filter_map(|e| match &e.body {
                Body::Changes(cs) => Some(cs),
                _ => None,
            })
            .flatten()
            .find_map(|c| match &c.change {
                Change::Create { node, kind, .. } if kind.as_str().starts_with(prefix) => {
                    Some(*node)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {prefix} created by {entries:?}"))
    }

    fn ask(&mut self, what: &str, yes: bool, detail: impl std::fmt::Debug) {
        if self.only_seen {
            println!("SEEN {}  {what}  {detail:?}", if yes { "yes" } else { "NO " });
            return;
        }
        println!("ASK {}  {what}  {detail:?}", if yes { "yes" } else { "NO " });
        if !yes {
            self.no.push(what.to_owned());
        }
    }

    /// What the world says of its stream, its shipping, its archive and, on the new build, its loads in the air.
    fn healthy(&mut self, stage: &str, in_air: Option<i128>) {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let text = std::fs::read_to_string(self.w.dir.join("health.json")).unwrap_or_default();
            let health = json::parse(&text).unwrap_or(json::Value::Null);
            let state = |k: &str| {
                let v = health.get(k).and_then(|v| v.get("state"));
                v.and_then(json::Value::str).unwrap_or("none").to_owned()
            };
            let said = ["stream", "shipping", "archive"].map(state);
            let air = health.get("loads_in_air").and_then(|v| v.get("count"));
            let air = air.and_then(|v| match v {
                json::Value::Int(n) => Some(*n),
                _ => None,
            });
            let well = said == ["serving", "current", "current"]
                && (in_air.is_none() || air == in_air);
            if well || Instant::now() > until {
                self.ask(
                    &format!("{stage}: its stream, shipping and archive are well, its loads in the air counted"),
                    well,
                    (said, air),
                );
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Whether stage 2 asks what the others ask.
    fn plays_on(&self) -> bool {
        let text = std::fs::read_to_string(self.w.dir.join("entries/eden.chest.json"));
        json::parse(&text.expect("the chest's entry"))
            .unwrap()
            .get("links")
            .is_some()
    }

    /// The world as its log leaves it, each part applied after the one before.
    fn state(&self) -> State {
        self.copy(&self.parts()).tree().to_state()
    }

    fn copy(&self, parts: &[replica::effects::Part]) -> replica::apply::Replica {
        fn find(dir: &Path, name: &str) -> Option<PathBuf> {
            std::fs::read_dir(dir).ok()?.find_map(|e| {
                let p = e.ok()?.path();
                match p.is_dir() {
                    true => find(&p, name),
                    false => (p.file_name()?.to_str()? == name).then_some(p),
                }
            })
        }
        let header = to_hex(&parts[0].header);
        let file = find(&self.w.dir.join("views"), &header).expect("the served header");
        let header = replica::effects::Header::read(&std::fs::read(file).unwrap()).unwrap();
        let mut copy = replica::apply::Replica::start(header.stored()).unwrap();
        for part in parts.iter().filter(|p| !p.effects.is_empty()) {
            copy.apply(part).expect("the log goes on");
        }
        copy
    }

    /// What of `state` the archive is compared by: the things that stand in public, where each is and its state.
    fn public(&self, state: &State) -> BTreeMap<String, String> {
        let names = self.nodes.iter().filter(|(k, _)| {
            ["crate_", "chest_", "piste", "quiz"].iter().any(|p| k.starts_with(p))
        });
        names
            .map(|(k, id)| {
                let n = state.nodes.get(id);
                let of = n.map(|n| {
                    let set: Vec<_> = n.fields.range(28..40).collect();
                    (n.parent, n.slot, n.place.clone(), format!("{set:?}"))
                });
                (k.clone(), format!("{of:?}"))
            })
            .collect()
    }

    fn body(&self, soul: usize) -> Option<Id> {
        let s = self.w.souls[soul];
        let state = self.state();
        state
            .links
            .values()
            .find(|l| l.ty.as_str() == "souls:body-of" && l.ends.contains(&s))
            .map(|l| if l.ends[0] == s { l.ends[1] } else { l.ends[0] })
    }

    fn at(&self, soul: usize) -> Option<Vec3> {
        self.row(self.body(soul)?)
    }

    /// Where the thing `name` is: its parent, its slot, its height there (µm).
    fn put(&self, name: &str) -> (Option<Id>, Option<u64>, Option<i64>) {
        let state = self.state();
        let Some(n) = state.nodes.get(&self.nodes[name]) else {
            return (None, None, None);
        };
        let high = match &n.place {
            Some(Value::Map(m)) => m.values().find_map(|v| match v {
                Value::Array(a) if a.len() == 3 => match a[1] {
                    Value::Uint(y) => i64::try_from(y).ok(),
                    Value::Nint(y) => i64::try_from(y).ok().map(|y| -1 - y),
                    _ => None,
                },
                _ => None,
            }),
            _ => None,
        };
        (n.parent, n.slot, high)
    }

    fn field(&self, name: &str, n: u64) -> Option<Value> {
        let state = self.state();
        state.nodes.get(&self.nodes[name])?.fields.get(&n).cloned()
    }

    /// The answer that ends what `soul` last sent, within `secs`: none when there is none.
    fn end(&mut self, soul: usize, secs: u64) -> Option<Got> {
        let until = Instant::now() + Duration::from_secs(secs);
        let s = &mut self.hands[soul].s;
        loop {
            let left = until.checked_duration_since(Instant::now())?;
            s.set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .unwrap();
            let mut len = [0u8; 4];
            s.read_exact(&mut len).ok()?;
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            s.read_exact(&mut frame).ok()?;
            let got = read_answer(&decode(&frame).ok()?.value);
            if got.kind != 3 {
                return Some(got);
            }
        }
    }

    fn act(
        &mut self,
        soul: usize,
        verb: &str,
        target: Option<Id>,
        p: BTreeMap<u64, Value>,
    ) -> Got {
        self.hands[soul].send_to(verb, target, p);
        self.end(soul, 60).unwrap_or(Got {
            kind: 0,
            why: "no answer in 60 s".into(),
            entries: Vec::new(),
        })
    }

    /// `soul` acts on the thing `name`; whether it was done.
    fn on(&mut self, soul: usize, verb: &str, name: &str) -> Got {
        let node = self.nodes[name];
        self.act(soul, verb, Some(node), BTreeMap::new())
    }

    fn with(&mut self, soul: usize, verb: &str, target: Id, what: &str) -> Got {
        let arg = Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            self.nodes[what].to_value(),
        ]);
        let p = BTreeMap::from([(1, Value::Array(vec![arg]))]);
        self.act(soul, verb, Some(target), p)
    }

    fn walk(&mut self, soul: usize, [x, z]: [i64; 2]) -> Got {
        let to = Vec3::new(x * 1000, 0, z * 1000);
        let p = BTreeMap::from([(1, Value::Array(vec![int(to.x), int(0), int(to.z)]))]);
        let ground = self.w.ground;
        let got = self.act(soul, "eden:walk", Some(ground), p);
        if got.kind != 1 {
            println!("walk of Soul {soul} to {x},{z}: {got:?}");
        }
        got
    }

    /// Souls `[front, back]` take up the crate `name` lying at `at`, mm.
    fn lift(&mut self, [front, back]: [usize; 2], name: &str, at: [i64; 2]) -> Id {
        let [b, f] = sim::activity::carry::Load::of(&crate_entry())
            .unwrap()
            .places()
            .map(|v| v / 1000);
        for (soul, z) in [(front, f), (back, b)] {
            self.walk(soul, [at[0] - 2000, at[1] + z]);
            let got = self.walk(soul, [at[0], at[1] + z]);
            assert_eq!(got.kind, 1, "to its place at {name}: {got:?}");
        }
        let partner = self.body(back).unwrap().to_value();
        let ground = self.w.ground;
        let got = self.act(
            front,
            "activity:offer",
            Some(ground),
            BTreeMap::from([
                (1, pinned_activity(&self.w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![partner])),
            ]),
        );
        assert_eq!(got.kind, 1, "offer: {got:?}");
        let crew = self.made(&got.entries, "mars:carry_activity@");
        let got = self.act(back, "activity:accept", Some(crew), BTreeMap::new());
        assert_eq!(got.kind, 1, "accept: {got:?}");
        let got = self.lift_again(front, crew, name);
        assert_eq!(got.kind, 1, "lift {name}: {got:?}");
        crew
    }

    fn lift_again(&mut self, soul: usize, crew: Id, name: &str) -> Got {
        let load = BTreeMap::from([(1, self.nodes[name].to_value())]);
        self.act(soul, "carry:lift", Some(crew), load)
    }

    /// The crew's front walks `x` mm east, with its load.
    fn carry(&mut self, front: usize, x: i64) -> Got {
        let at = self.at(front).unwrap();
        self.walk(front, [at.x / 1000 + x, at.z / 1000])
    }

    /// What stands where: every node and link of the log's world, and every Soul's body by its last row.
    fn seen(&self) -> Seen {
        std::thread::sleep(Duration::from_secs(1));
        let state = self.state();
        Seen {
            rows: (0..self.w.souls.len()).map(|s| self.at(s)).collect(),
            records: self.parts().len(),
            state,
        }
    }

    /// The same once every body is still: one goes on settling for a moment after its walk is answered.
    fn seen_still(&self) -> Seen {
        let mut last = self.seen();
        for _ in 0..20 {
            let next = self.seen();
            let still = next.rows == last.rows;
            last = next;
            if still {
                return last;
            }
        }
        println!("  not still after 20 s");
        last
    }

    fn name_of(&self, id: Id) -> String {
        let known = self.nodes.iter().find(|(_, n)| **n == id);
        known.map_or_else(|| replica::world_model::show(id), |(k, _)| k.clone())
    }

    /// Whether everything of `before` stands where it stood; every difference is printed.
    /// `hands`: loads a crew holds and their crews, which a restart sets down; asked about by themselves.
    fn compare(&mut self, stage: &str, before: &Seen, hands: &[Id]) {
        let after = self.seen();
        let (mut moved, mut changed) = (Vec::new(), Vec::new());
        for (id, b) in &before.state.nodes {
            if hands.contains(id) {
                println!("  in hands: {} -> {:?}", self.name_of(*id), after.state.nodes.get(id).map(|n| (n.parent, n.slot, &n.place)));
                continue;
            }
            let name = format!("{} ({})", self.name_of(*id), b.kind.as_str());
            let Some(a) = after.state.nodes.get(id) else {
                moved.push(format!("{name} is gone"));
                continue;
            };
            if (a.parent, a.slot, &a.place) != (b.parent, b.slot, &b.place) {
                moved.push(format!(
                    "{name}: {:?} -> {:?}",
                    (b.parent, b.slot, &b.place),
                    (a.parent, a.slot, &a.place)
                ));
            }
            let keys: std::collections::BTreeSet<u64> =
                b.fields.keys().chain(a.fields.keys()).copied().collect();
            for k in keys {
                if a.fields.get(&k) != b.fields.get(&k) {
                    let cut = |v: Option<&Value>| {
                        format!("{v:?}").chars().take(160).collect::<String>()
                    };
                    changed.push(format!(
                        "{name} field {k}: {} -> {}",
                        cut(b.fields.get(&k)),
                        cut(a.fields.get(&k))
                    ));
                }
            }
        }
        for (id, l) in before.state.links.iter() {
            if after.state.links.get(id) != Some(l) && !l.ends.iter().any(|e| hands.contains(e)) {
                let ends = l.ends.map(|e| self.name_of(e));
                moved.push(format!("link {} {ends:?} is gone", l.ty.as_str()));
            }
        }
        let made: Vec<String> = after
            .state
            .nodes
            .iter()
            .filter(|(id, _)| !before.state.nodes.contains_key(id))
            .map(|(id, n)| format!("{} ({})", self.name_of(*id), n.kind.as_str()))
            .collect();
        for line in &changed {
            println!("  changed: {line}");
        }
        for line in &made {
            println!("  made: {line}");
        }
        println!("  records {} -> {}", before.records, after.records);
        self.ask(
            &format!("{stage}: every thing and link where it stood"),
            moved.is_empty(),
            &moved,
        );
        let bodies: Vec<_> = before
            .rows
            .iter()
            .zip(&after.rows)
            .enumerate()
            .filter(|(i, (b, a))| b != a && !self.moving.contains(i))
            .collect();
        self.ask(
            &format!("{stage}: every body where it stood"),
            bodies.is_empty(),
            &bodies,
        );
        self.ask(
            &format!("{stage}: the log goes on"),
            after.records >= before.records,
            after.records,
        );
        let lost = self.lost.take();
        self.ask(
            &format!("{stage}: every record read before is in the log as it was"),
            lost.is_empty(),
            &lost,
        );
    }

    /// Whether the store's archive holds the world as it is now, and as it was at every moment asked before.
    fn history(&mut self, stage: &str) {
        let parts = self.parts();
        let copy = self.copy(&parts);
        let at = parts
            .iter()
            .flat_map(|p| p.effects.iter().map(|e| e.envelope.at))
            .max()
            .unwrap();
        self.moments
            .push((stage.into(), at, self.public(&copy.tree().to_state())));
        let store = directoryd::directory::s3::S3::from_url(&self.stand_in.url("souls"), |k| {
            if k == "AWS_ACCESS_KEY_ID" { KEY_ID.into() } else { String::new() }
        })
        .unwrap();
        let store = supervisor::bucket::Under {
            store,
            prefix: match std::fs::read_to_string(self.w.dir.join("generation")) {
                Ok(l) => format!("g/{}/h/{}/{}/", l.trim(), self.name, to_hex(&self.w.root.scope().0)),
                Err(_) => format!("h/{}/{}/", self.name, to_hex(&self.w.root.scope().0)),
            },
        };
        for (when, at, stood) in self.moments.clone() {
            let until = Instant::now() + Duration::from_secs(90);
            let differs = loop {
                let differs = match archive::seek(&store, "", copy.header(), at) {
                    Ok(got) => {
                        let got = self.public(&got.state);
                        let off = stood.iter().filter(|(k, v)| got.get(*k) != Some(v));
                        off.map(|(k, v)| format!("{k}: {v} archived as {:?}", got.get(k)))
                            .collect::<Vec<_>>()
                    }
                    Err(e) => vec![format!("{}: {}", e.name, e.detail)],
                };
                if differs.is_empty() || Instant::now() > until {
                    break differs;
                }
                std::thread::sleep(Duration::from_secs(2));
            };
            self.ask(
                &format!("{stage}: the archive holds the world of \"{when}\""),
                differs.is_empty(),
                differs,
            );
        }
    }

    /// Whether the thing `name` lies on the ground within `secs`, and how long it took.
    fn down(&self, name: &str, secs: u64) -> Option<Duration> {
        let began = Instant::now();
        loop {
            let (on, _, high) = self.put(name);
            if on == Some(self.w.ground) && high.unwrap_or(0) < 100_000 {
                return Some(began.elapsed());
            }
            if began.elapsed() > Duration::from_secs(secs) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// What a restart leaves of a load that a crew holds: the world sets it down, the crew stays a crew, lifts it again
    /// and carries it on.
    fn holds_on(&mut self, stage: &str, front: usize, crew: Id, name: &str) {
        let down = self.down(name, 30);
        self.ask(
            &format!("{stage}: the load its crew held is set down by the world"),
            down.is_some(),
            (down, self.put(name)),
        );
        let state = self.state();
        let members = state.links.values();
        let members = members.filter(|l| l.ty.as_str() == "souls:member" && l.ends.contains(&crew));
        let members = members.count();
        self.ask(&format!("{stage}: the crew is still two"), members == 2, members);
        if down.is_some() {
            self.to_its_ends([front, front + 1], name);
        }
        let got = self.lift_again(front, crew, name);
        self.ask(&format!("{stage}: it lifts its load again"), got.kind == 1, &got);
        let from = self.ground_at(crew);
        let got = self.carry(front, 1000);
        std::thread::sleep(Duration::from_millis(500));
        let to = self.ground_at(crew);
        let moved = from.zip(to).map(|(a, b)| (b[0] - a[0]) / 1000);
        self.ask(
            &format!("{stage}: and carries it a metre on"),
            got.kind == 1 && self.put(name).0 == Some(crew) && moved.is_some_and(|m| m > 800),
            (&got, moved),
        );
    }

    /// Where node `id` stands on the ground, x and z, µm.
    fn ground_at(&self, id: Id) -> Option<[i64; 2]> {
        let whole = |v: &Value| match v {
            Value::Uint(n) => i64::try_from(*n).ok(),
            Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
            _ => None,
        };
        let state = self.state();
        let Some(Value::Map(place)) = &state.nodes.get(&id)?.place else {
            return None;
        };
        match place.get(&2)? {
            Value::Array(a) => Some([whole(&a[0])?, whole(&a[2])?]),
            _ => None,
        }
    }

    /// A crew's two, front and back, each to its end of the load that lies on the ground.
    fn to_its_ends(&mut self, souls: [usize; 2], name: &str) {
        let [b, f] = sim::activity::carry::Load::of(&crate_entry())
            .unwrap()
            .places()
            .map(|v| v / 1000);
        let [x, z] = self.ground_at(self.nodes[name]).unwrap().map(|v| v / 1000);
        for (soul, end) in souls.into_iter().zip([f, b]) {
            // A walk that names the crew is its load's.
            let crew = self.hands[soul].crew.take();
            self.walk(soul, [x - 2000, z + end]);
            self.walk(soul, [x, z + end]);
            self.hands[soul].crew = crew;
        }
    }

    fn done(self) {
        let no = self.no.clone();
        drop(self);
        assert!(no.is_empty(), "answered no: {no:#?}");
    }
}

struct Seen {
    state: State,
    rows: Vec<Option<Vec3>>,
    records: usize,
}

/// The Souls `short` of the seeded world in `dir` 700 mm high, so that one stands under a held load.
fn shorten(dir: &Path, short: &[usize]) {
    let bodies = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"short","hash":"{}","size":"standard","height":700,"hover":0}}]}}"#,
        "31".repeat(32)
    );
    std::fs::write(dir.join("bodies.json"), bodies).unwrap();
    let file = dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let (_, json::Value::Arr(rows)) = top.iter_mut().find(|(k, _)| k == "souls").unwrap() else {
        panic!("souls")
    };
    for n in short {
        let json::Value::Arr(row) = &mut rows[*n] else {
            panic!("a Soul")
        };
        row.push(json::Value::s("short"));
    }
    std::fs::write(file, meta.to_json()).unwrap();
}

const CHESTS: [[i64; 2]; 2] = [[-24_000, 29_000], [-24_000, 34_000]];
const BOWLS: [[i64; 2]; 4] = [
    [-28_000, 27_000],
    [-28_000, 28_500],
    [-28_000, 30_000],
    [-28_000, 34_000],
];

fn chests_and_bowls() -> Vec<Thing> {
    let mut out = vec![
        thing("chest_1", "chest", CHESTS[0]),
        thing("chest_2", "chest", CHESTS[1]),
    ];
    for (i, at) in BOWLS.iter().enumerate() {
        out.push(thing(&format!("bowl_{}", i + 1), "bowl", *at));
    }
    out
}

impl Place {
    fn front_of(&mut self, soul: usize, chest: usize) {
        let [x, z] = CHESTS[chest - 1];
        self.walk(soul, [x, z + 1200]);
    }

    /// `soul` fetches the bowl `bowl` into its hand.
    fn fetch(&mut self, soul: usize, bowl: usize) -> Got {
        let [x, z] = BOWLS[bowl - 1];
        self.walk(soul, [x + 600, z]);
        let body = self.body(soul).unwrap();
        self.with(soul, "eden:pick_up", body, &format!("bowl_{bowl}"))
    }

    /// `soul` puts a bowl in a chest and shuts it, and locks it when `lock`.
    fn fill(&mut self, stage: &str, soul: usize, bowl: usize, chest: usize, lock: bool) {
        let name = format!("chest_{chest}");
        let mut said = vec![self.fetch(soul, bowl)];
        self.front_of(soul, chest);
        said.push(self.on(soul, "eden:open", &name));
        let node = self.nodes[&name];
        said.push(self.with(soul, "eden:put_in", node, &format!("bowl_{bowl}")));
        said.push(self.on(soul, "eden:close", &name));
        if lock {
            said.push(self.on(soul, "eden:lock", &name));
        }
        let inside = self.put(&format!("bowl_{bowl}")).0 == Some(node);
        self.ask(
            &format!("{stage}: chest {chest} filled and shut, locked: {lock}"),
            said.iter().all(|g| g.kind == 1) && inside,
            &said,
        );
    }

    /// The chest's whole play: `keeper` locked chest 1 with `one` in it, chest 2 is shut with `two` in it. It ends as it
    /// began, but for the bowls: `one` and `two` have changed places.
    fn play_chests(&mut self, stage: &str, keeper: usize, other: usize, one: usize, two: usize) {
        let (a, b) = (self.nodes["chest_1"], self.nodes["chest_2"]);
        self.front_of(other, 1);
        for verb in ["eden:unlock", "eden:unlock_unkept", "eden:open"] {
            let got = self.on(other, verb, "chest_1");
            self.ask(
                &format!("{stage}: {verb} of the locked chest by another Soul is refused"),
                got.kind == 2,
                &got,
            );
        }
        let (one, two) = (format!("bowl_{one}"), format!("bowl_{two}"));
        // Another Soul empties the shut chest that nobody locked.
        self.front_of(other, 2);
        let got = self.on(other, "eden:open", "chest_2");
        self.ask(&format!("{stage}: the unlocked chest opens"), got.kind == 1, &got);
        let got = self.with(other, "eden:take_out", b, &two);
        let out = self.put(&two).0 != Some(b);
        self.ask(
            &format!("{stage}: a thing is taken out of it"),
            got.kind == 1 && out,
            &got,
        );
        // Its keeper unlocks the other, takes its thing out and puts the second in.
        self.front_of(keeper, 1);
        let mut said = vec![self.on(keeper, "eden:unlock", "chest_1")];
        said.push(self.on(keeper, "eden:open", "chest_1"));
        said.push(self.with(keeper, "eden:take_out", a, &one));
        let out = self.put(&one).0 != Some(a);
        self.ask(
            &format!("{stage}: its keeper unlocks the locked chest and takes its thing out"),
            said.iter().all(|g| g.kind == 1) && out,
            &said,
        );
        self.walk(keeper, [CHESTS[0][0] + 1500, CHESTS[0][1] + 1800]);
        self.front_of(other, 1);
        let got = self.on(other, "eden:look_in", "chest_1");
        println!("  look_in: {got:?}");
        let mut said = vec![self.with(other, "eden:put_in", a, &two)];
        said.push(self.on(other, "eden:close", "chest_1"));
        self.front_of(other, 2);
        self.front_of(keeper, 1);
        said.push(self.on(keeper, "eden:lock", "chest_1"));
        let inside = self.put(&two).0 == Some(a);
        self.ask(
            &format!("{stage}: a thing is put in, the chest shut and locked again"),
            said.iter().all(|g| g.kind == 1) && inside,
            &said,
        );
        self.walk(other, [CHESTS[1][0] + 1500, CHESTS[1][1] + 1800]);
        self.front_of(keeper, 2);
        let got = self.on(keeper, "eden:look_in", "chest_2");
        println!("  look_in: {got:?}");
        let mut said = vec![self.with(keeper, "eden:put_in", b, &one)];
        said.push(self.on(keeper, "eden:close", "chest_2"));
        let inside = self.put(&one).0 == Some(b);
        self.ask(
            &format!("{stage}: the other thing is put in the unlocked chest, and it is shut"),
            said.iter().all(|g| g.kind == 1) && inside,
            &said,
        );
        self.front_of(other, 2);
    }

    /// `soul` walks 2 m and back and says something.
    fn walk_and_talk(&mut self, stage: &str, soul: usize, at: [i64; 2]) {
        let there = self.walk(soul, [at[0], at[1] + 2000]);
        let got = self.walk(soul, at);
        self.ask(
            &format!("{stage}: a Soul walks"),
            there.kind == 1 && got.kind == 1,
            (&there, &got),
        );
        let line = Value::Bytes(format!("said {stage}").into_bytes());
        let words = Value::Map(BTreeMap::from([(worldd::words::WORDS, line)]));
        let got = self.act(soul, "eden:say", None, BTreeMap::from([(1, words)]));
        self.ask(&format!("{stage}: a Soul talks"), got.kind == 1, &got);
    }
}

const A: [i64; 2] = [-36_000, 38_000];
const B: [i64; 2] = [-36_000, 50_000];
const C: [i64; 2] = [-36_000, 26_000];
const PISTE: [i64; 2] = [-20_000, 56_000];
const QUIZ: [i64; 2] = [-24_000, 44_000];
const TALK: [i64; 2] = [-20_000, 34_000];

/// The library of the old build with this test's own entries beside it.
fn library(tag: &str) -> PathBuf {
    let out = given("THERE_OUT").join(format!("{tag}-library"));
    copy_all(&given("THERE_OLD_KINDS"), &out);
    std::fs::write(out.join("crate.json"), crate_entry().to_json()).unwrap();
    out
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_world_goes_to_the_new_build_back_and_forward_again() {
    let library = library("a");
    let mut things = chests_and_bowls();
    things.extend([
        thing("crate_a", "crate", A),
        thing("piste", "petanque_piste", PISTE),
        thing("quiz", "quiz", QUIZ),
    ]);
    let mut p = Place::new("a", &library, &things, 12, &[]);
    let int_of = |v: Option<Value>| match v {
        Some(Value::Uint(n)) => n,
        _ => 0,
    };
    let (old, new) = (p.old.clone(), p.new.clone());
    p.answers("0 old", &old);
    p.walk_and_talk("0 old", 11, TALK);
    let before = p.seen_still();
    let ok = p.forward();
    p.ask("1 new: it starts", ok, "deploy");
    p.answers("1 new", &new);
    p.compare("1 new", &before, &[]);

    // A load held by a crew, two games under way; two chests.
    p.fill("1 new", 8, 1, 1, true);
    p.fill("1 new", 8, 2, 2, false);
    p.walk(8, [QUIZ[0], QUIZ[1] - 300]);
    let got = p.on(8, "eden:vote_side_a", "quiz");
    p.ask("1 new: a vote in the quiz", got.kind == 1, &got);
    p.walk(9, [PISTE[0] - 800, PISTE[1] - 6500]);
    p.walk(10, [PISTE[0] + 800, PISTE[1] - 6500]);
    let said = [
        p.on(9, "eden:join_side_a", "piste"),
        p.on(10, "eden:join_side_b", "piste"),
        p.on(9, "eden:throw_jack", "piste"),
        p.on(9, "eden:score_side_a", "piste"),
    ];
    p.ask(
        "1 new: a round of petanque under way",
        said.iter().all(|g| g.kind == 1),
        &said,
    );
    let crew_a = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 4000);
    p.ask("1 new: a crew carries", got.kind == 1, &got);
    p.history("1 new");
    p.healthy("1 new", Some(0));
    let before = p.seen_still();
    let ok = p.back();
    p.ask("2 old: it starts", ok, "deploy rollback");
    p.answers("2 old", &old);
    let hands = [p.nodes["crate_a"], crew_a];
    p.compare("2 old", &before, &hands);
    p.walk_and_talk("2 old", 11, TALK);
    p.holds_on("2 old", 0, crew_a, "crate_a");
    let got = p.on(10, "eden:score_side_b", "piste");
    let score = [31, 32].map(|n| int_of(p.field("piste", n)));
    p.ask(
        "2 old: the round goes on",
        got.kind == 1 && score == [1, 1],
        (&got, score),
    );
    let got = p.on(8, "eden:vote_side_a", "quiz");
    p.ask("2 old: a second vote is still refused", got.kind == 2, &got);
    p.walk(11, [QUIZ[0], QUIZ[1] - 300]);
    let got = p.on(11, "eden:vote_side_b", "quiz");
    let score = [30, 31].map(|n| int_of(p.field("quiz", n)));
    p.ask(
        "2 old: the quiz goes on",
        got.kind == 1 && score == [1, 1],
        (&got, score),
    );
    let kept = p.plays_on();
    if kept {
        p.play_chests("2 old", 8, 11, 1, 2);
    } else {
        println!("NOT ASKED 2: see the release notes");
    }
    p.history("2 old");
    p.healthy("2 old", None);

    let before = p.seen_still();
    let ok = p.forward();
    p.ask("3 new: it starts", ok, "deploy");
    p.answers("3 new", &new);
    let hands = [p.nodes["crate_a"], crew_a];
    p.compare("3 new", &before, &hands);
    p.walk_and_talk("3 new", 11, TALK);
    p.holds_on("3 new", 0, crew_a, "crate_a");
    let got = p.on(9, "eden:score_side_a", "piste");
    let score = [31, 32].map(|n| int_of(p.field("piste", n)));
    p.ask(
        "3 new: the round goes on",
        got.kind == 1 && score == [2, 1],
        (&got, score),
    );
    let got = p.on(11, "eden:ask_next_question", "quiz");
    p.ask(
        "3 new: the quiz goes on",
        got.kind == 1 && int_of(p.field("quiz", 32)) == 2,
        &got,
    );
    let (one, two) = if kept { (2, 1) } else { (1, 2) };
    p.play_chests("3 new", 8, 11, one, two);
    p.history("3 new");
    p.healthy("3 new", Some(0));

    // Beside the switches: the new build only started again.
    let before = p.seen_still();
    p.switched(|p| {
        p.pin(&new);
        true
    });
    p.compare("4 new again", &before, &hands);
    p.holds_on("4 new again", 0, crew_a, "crate_a");
    p.done();
}

/// How the world of the scene is stopped and started: which build plays it, and which starts after it.
#[derive(Clone, Copy, PartialEq)]
enum Start {
    NewThenOld,
    NewAgain,
    OldAgain,
}

/// Two loads in the air over a short Soul each, one left there and one whose carriers' leaves wait, and a load a crew
/// holds beside them; then the world stops and starts as `how` says: what goes on, and whether a bowl some metres off is picked up.
fn loads_in_the_air(tag: &str, how: Start) {
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.extend([
        thing("crate_a", "crate", A),
        thing("crate_b", "crate", B),
        thing("crate_c", "crate", C),
    ]);
    things.extend(pen(&library, B));
    let mut p = Place::new(tag, &library, &things, 12, &[4, 7]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE {tag}");
    p.only_seen = true;
    if how == Start::OldAgain {
        p.answers("1 (the earlier build)", &old);
    } else {
        let ok = p.forward();
        p.ask("1 new: it starts", ok, "deploy");
        p.answers("1 new", &new);
    }
    let crew_a = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 4000);
    p.ask("1 new: a crew carries", got.kind == 1, &got);
    p.lift([2, 3], "crate_b", B);
    p.carry(2, 100);
    p.walk(4, [B[0] - 1900, B[1]]);
    let got = p.walk(4, [B[0] + 100, B[1]]);
    p.ask("1 new: a Soul stands under the load", got.kind == 1, &got);
    for soul in [3, 2] {
        let got = p.act(soul, "life:leave", None, BTreeMap::new());
        p.ask("1 new: a carrier leaves the world", got.kind == 1, &got);
    }
    std::thread::sleep(Duration::from_secs(3));
    let hangs = p.put("crate_b");
    p.ask(
        "1 new: its load hangs in the air",
        hangs.0 == Some(p.w.ground) && hangs.2.unwrap_or(0) > 100_000,
        (hangs, p.field("crate_b", 167)),
    );
    let crew_c = p.lift([5, 6], "crate_c", C);
    p.carry(5, 4000);
    p.walk(7, [C[0] + 2000, C[1]]);
    let got = p.walk(7, [C[0] + 4000, C[1]]);
    p.ask("1 new: a Soul stands under the next load", got.kind == 1, &got);
    let got = p.fetch(8, 1);
    p.ask("1 new: a bowl is picked up 4 m from the second load", got.kind == 1, &got);
    for soul in [5, 6] {
        p.hands[soul].send("activity:leave", crew_c, BTreeMap::new());
    }
    std::thread::sleep(Duration::from_secs(2));
    let waits: Vec<_> = [5, 6].map(|soul| p.end(soul, 1)).into();
    p.ask(
        "1 new: two leaves wait",
        waits.iter().all(Option::is_none) && p.put("crate_c").0 == Some(crew_c),
        &waits,
    );

    // Soon after the last act, the leaves still under way: a pause of 20 s here hid what this scene is for.
    let before = p.seen();
    let (stage, build) = match how {
        Start::NewThenOld => ("2 old", old),
        Start::NewAgain => ("2 new again", new),
        Start::OldAgain => ("2 old again", old),
    };
    if how == Start::NewThenOld {
        p.back();
    } else {
        p.switched(|p| {
            p.pin(&build);
            true
        });
    }
    p.answers(stage, &build);
    let hands = [p.nodes["crate_a"], crew_a, p.nodes["crate_c"], crew_c];
    p.compare(stage, &before, &hands);
    let gone = !p.state().nodes.contains_key(&crew_c);
    p.ask(&format!("{stage}: the two leaves that waited are done"), gone, p.put("crate_c"));
    let hung = p.put("crate_b");
    p.ask(&format!("{stage}: the load left in the air is where it was"), hung == hangs, hung);
    let got = p.fetch(9, 2);
    p.ask(&format!("{stage}: a bowl is picked up while a Soul stands under each"), got.kind == 1, &got);
    p.holds_on(stage, 0, crew_a, "crate_a");
    for (soul, at) in [(7, C), (4, B)] {
        let got = p.walk(soul, [at[0] - 3000, at[1]]);
        p.ask(&format!("{stage}: Soul {soul} walks out from under"), got.kind == 1, &got);
    }
    std::thread::sleep(Duration::from_secs(5));
    println!("  then: {:?} {:?}", p.put("crate_b"), p.put("crate_c"));
    let got = p.fetch(10, 3);
    p.ask(&format!("{stage}: a bowl is picked up once nobody stands under them"), got.kind == 1, &got);
    println!("  the crew's load at the end: {:?}", p.put("crate_a"));
    p.done();
}

#[test]
#[ignore = "needs two builds; seen, not judged: there-and-back.sh with THERE_AIR=1"]
fn loads_in_the_air_on_the_old_build() {
    ["c", "c2", "c3"].map(|tag| loads_in_the_air(tag, Start::NewThenOld));
}

#[test]
#[ignore = "needs two builds; seen, not judged: there-and-back.sh with THERE_AIR=1"]
fn loads_in_the_air_on_the_new_build_started_again() {
    ["d", "d2", "d3"].map(|tag| loads_in_the_air(tag, Start::NewAgain));
}

#[test]
#[ignore = "needs two builds; seen, not judged: there-and-back.sh with THERE_AIR=1"]
fn loads_in_the_air_on_the_old_build_started_again() {
    ["e", "e2", "e3"].map(|tag| loads_in_the_air(tag, Start::OldAgain));
}

/// The chest on the old build with the entry the new one gave it: the pin goes back and the entries do not.
#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_chest_keeps_its_entry_on_the_old_build() {
    let library = library("b");
    let mut p = Place::new("b", &library, &chests_and_bowls(), 2, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    p.answers("0 old", &old);
    p.walk_and_talk("0 old", 1, TALK);
    let ok = p.forward();
    p.ask("1 new: it starts", ok, "deploy");
    p.answers("1 new", &new);
    p.fill("1 new", 0, 1, 1, true);
    p.fill("1 new", 0, 2, 2, false);
    p.play_chests("1 new", 0, 1, 1, 2);
    let before = p.seen_still();
    p.switched(|p| {
        p.pin(&old);
        true
    });
    p.answers("2 old, entry kept", &old);
    p.compare("2 old, entry kept", &before, &[]);
    p.play_chests("2 old, entry kept", 0, 1, 2, 1);
    let before = p.seen_still();
    p.switched(|p| {
        p.pin(&new);
        true
    });
    p.answers("3 new", &new);
    p.compare("3 new", &before, &[]);
    p.play_chests("3 new", 0, 1, 1, 2);
    p.done();
}

// What a world brings with it that the first scene's does not: a log that was cut, sleep, acts under way, an earlier
// release still, damaged words, a disk with no room.

impl Place {
    /// Stops and starts the world as it is pinned.
    fn restart(&self) -> bool {
        let unit = format!("worldd@{}.service", self.name);
        let ok = self.systemctl(&["restart", &unit]).status().unwrap().success();
        let _ = connect_socket(&self.socket).flush();
        ok
    }

    /// After a switch: it went, that build answers, and all stands where `before` had it.
    fn arrived(&mut self, stage: &str, build: &str, ok: bool, before: &Seen, hands: &[Id]) {
        self.ask(&format!("{stage}: it starts"), ok, "deploy");
        self.answers(stage, build);
        self.compare(stage, before, hands);
    }

    /// `soul` opens chest 2, which nobody locked, takes the bowl out, puts it back and shuts it; the bowl is put in
    /// first when it is not there yet. With an entry from before a chest held things, it is opened and shut.
    fn out_and_in(&mut self, stage: &str, soul: usize, bowl: usize) {
        let (chest, name) = (self.nodes["chest_2"], format!("bowl_{bowl}"));
        if !self.plays_on() {
            self.front_of(soul, 2);
            let said = [self.on(soul, "eden:open", "chest_2"), self.on(soul, "eden:close", "chest_2")];
            let yes = said.iter().all(|g| g.kind == 1);
            self.ask(&format!("{stage}: a chest is opened and shut (its entry holds nothing)"), yes, &said);
            return;
        }
        if self.put(&name).0 != Some(chest) {
            self.fill(stage, soul, bowl, 2, false);
        }
        self.front_of(soul, 2);
        let mut said = vec![self.on(soul, "eden:open", "chest_2")];
        said.push(self.with(soul, "eden:take_out", chest, &name));
        let out = self.put(&name).0 != Some(chest);
        said.push(self.with(soul, "eden:put_in", chest, &name));
        said.push(self.on(soul, "eden:close", "chest_2"));
        let back = self.put(&name).0 == Some(chest);
        self.ask(
            &format!("{stage}: a thing is taken out of a chest and put back"),
            said.iter().all(|g| g.kind == 1) && out && back,
            &said,
        );
    }

    /// From which record the log is kept.
    fn first_record(&mut self, stage: &str) -> u64 {
        let first = self.keep();
        println!("  {stage}: the log is kept from record {first}");
        first
    }

    /// Whether the unit is down and ended asleep.
    fn asleep(&self) -> bool {
        let ended = std::fs::read_to_string(self.base.join("unit/status")).unwrap_or_default();
        let runs = self.systemctl(&["is-active"]).status().unwrap().success();
        ended.trim() == "75" && !runs
    }

    /// The world may sleep from its next start on, through the machine's own alarm daemon.
    fn let_it_sleep(&mut self) {
        let wake = self.base.join("bin/wake");
        let ctl = self.base.join("bin/systemctl");
        let text = format!("#!/usr/bin/env bash\nexec '{}' start \"worldd@$1.service\"\n", ctl.display());
        std::fs::write(&wake, text).unwrap();
        let mode = <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
        std::fs::set_permissions(&wake, mode).unwrap();
        let log = std::fs::File::create(self.base.join("unit/alarms.log")).unwrap();
        let mut c = Command::new(given("THERE_BIN").join("supervisor"));
        self.env(&mut c)
            .arg("alarms")
            .env("SOULS_SLEEP", "1")
            .env("SUPERVISOR_WAKE", &wake)
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log);
        self.alarms = Some(c.spawn().unwrap());
        std::thread::sleep(Duration::from_secs(1));
    }

    /// No Soul is connected, and the world goes to sleep by itself.
    fn falls_asleep(&mut self, stage: &str) -> Seen {
        self.let_go();
        let began = Instant::now();
        while !self.asleep() && began.elapsed() < Duration::from_secs(300) {
            std::thread::sleep(Duration::from_secs(1));
        }
        let log = std::fs::read_to_string(self.base.join("unit/log")).unwrap_or_default();
        let last: Vec<&str> = log.lines().filter(|l| l.contains("asleep") || l.contains("staying awake")).collect();
        self.ask(
            &format!("{stage}: the world falls asleep"),
            self.asleep(),
            (began.elapsed().as_secs(), last.last()),
        );
        self.seen()
    }

    /// The alarm daemon wakes the world, as a gateway asks it to, and the Souls are connected again.
    fn wakes(&mut self, stage: &str, build: &str) {
        let (ok, _) = self.run(&given("THERE_BIN").join("supervisor"), &["wake", &self.name]);
        self.ask(&format!("{stage}: the daemon takes the wake"), ok, "supervisor wake");
        self.take_up();
        self.answers(stage, build);
    }

    fn digest(&self) -> Option<String> {
        supervisor::deploy::entries_digest(&self.w.dir.join("entries"))
    }
}

/// A crew's load, two chests and bowls: what most of these scenes go on with.
fn with_a_load() -> Vec<Thing> {
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    things
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_world_whose_log_was_cut() {
    let library = library("f");
    let mut p = Place::new("f", &library, &with_a_load(), 4, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE f");
    // A cut waits for the archive's closed objects, and one closes at 64 MiB of records or as a world day ends. So the
    // log is cut by a build of the earlier release that differs in that one number (THERE_CUTTER, 64 KiB); then the
    // release itself serves the world.
    p.raw = "--compact-after 1 --checkpoint-every 20000".into();
    // A moment the archive is asked for at each later stage: all of it lies before the cut.
    p.walk_and_talk("0 old, before the cut", 3, TALK);
    p.history("0 old, before the cut");
    let began = p.kept.borrow().len() as u64;
    let mut first = 0;
    for _ in 0..4 {
        p.switched(Place::restart);
        for n in 0..20 {
            let z = TALK[1] + if n % 2 == 0 { 4000 } else { 0 };
            p.walk(3, [TALK[0], z]);
            first = p.keep();
        }
        if first > began {
            break;
        }
    }
    p.raw.clear();
    p.switched(Place::restart);
    p.answers("0 old", &old);
    p.ask(
        "0 old: the earlier build has cut its log, past the first moment the archive is asked for",
        first > began,
        (first, began),
    );
    if first <= began {
        p.done();
        return;
    }
    p.out_and_in("0 old", 2, 1);
    let crew = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 4000);
    p.ask("0 old: a crew carries", got.kind == 1, &got);
    p.walk_and_talk("0 old", 3, TALK);
    p.history("0 old");
    p.healthy("0 old", None);
    let hands = [p.nodes["crate_a"], crew];
    for (stage, back) in [("1 new", false), ("2 old", true), ("3 new", false)] {
        p.first_record(&format!("before {stage}"));
        let before = p.seen_still();
        let ok = if back { p.back() } else { p.forward() };
        p.arrived(stage, if back { &old } else { &new }, ok, &before, &hands);
        let now = p.first_record(stage);
        p.ask(&format!("{stage}: the log begins at its cut or later"), now >= first, now);
        p.walk_and_talk(stage, 3, TALK);
        p.holds_on(stage, 0, crew, "crate_a");
        p.out_and_in(stage, 2, 1);
        if back {
            p.once_more(stage, &old, &hands, Some((0, crew, "crate_a")));
        }
        p.history(stage);
        p.healthy(stage, if back { None } else { Some(0) });
    }
    p.done();
}

/// What becomes of a world that is moved asleep.
#[derive(Clone, Copy, PartialEq)]
enum Sleeper {
    /// The switch back finds it as the switch forward left it.
    NeverWoken,
    /// Woken on the new build and awake at the switch back.
    Woken,
    /// Woken on the new build, and asleep again at the switch back.
    AsleepAgain,
}

fn sleeper(tag: &str, how: Sleeper) {
    let library = library(tag);
    let mut p = Place::new(tag, &library, &chests_and_bowls(), 2, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE {tag}");
    let stage = |s: &str| format!("{tag} {s}");
    p.let_it_sleep();
    p.switched(Place::restart);
    p.answers(&stage("0 old"), &old);
    p.out_and_in(&stage("0 old"), 0, 1);
    p.walk_and_talk(&stage("0 old"), 1, TALK);
    let own = p.digest();
    let mut before = p.falls_asleep(&stage("0 old"));

    let (ok, said) = p.deployed("THERE_NEW", &new, &["--leave-asleep"]);
    p.ask(
        &stage("1 new: moved asleep"),
        ok && said.lines().any(|l| l == "MovedAsleep") && p.asleep(),
        "deploy --leave-asleep",
    );
    p.pinned_to(&stage("1 new, asleep"), &new);
    p.would_leave_out(&stage("1 new, asleep"));
    let moved = entries_in(&[p.w.dir.join("entries")]);
    let given_new = p.digest() != own;
    p.ask(&stage("1 new: it has the new build's entries"), given_new, "entries");
    if how != Sleeper::NeverWoken {
        p.wakes(&stage("1 new"), &new);
        p.compare(&stage("1 new"), &before, &[]);
        p.walk_and_talk(&stage("1 new"), 1, TALK);
        p.out_and_in(&stage("1 new"), 0, 1);
        before = match how {
            Sleeper::AsleepAgain => p.falls_asleep(&stage("1 new")),
            _ => p.seen_still(),
        };
    }
    if how == Sleeper::Woken {
        let ok = p.switched(|p| p.rolled_back(&["--leave-asleep"]));
        p.ask(&stage("2 old: it starts"), ok, "deploy rollback");
        p.answers(&stage("2 old"), &old);
    } else {
        let ok = p.rolled_back(&["--leave-asleep"]);
        p.ask(&stage("2 old: taken back asleep"), ok && p.asleep(), "deploy rollback");
        p.pinned_to(&stage("2 old, asleep"), &old);
        // Whole only where the earlier build kept a record of the set it served; else by kind.
        println!("SEEN {tag} its own entries are back whole: {}", p.digest() == own);
        p.wakes(&stage("2 old"), &old);
    }
    p.compare(&stage("2 old"), &before, &[]);
    p.entries_after_the_way_back(&stage("2 old"));
    p.gives_back(&stage("2 old"), &moved);
    p.leaves_none_out(&stage("2 old"));
    p.walk_and_talk(&stage("2 old"), 1, TALK);
    p.out_and_in(&stage("2 old"), 0, 1);
    p.once_more(&stage("2 old"), &old, &[], None);

    let before = p.falls_asleep(&stage("2 old"));
    let (ok, _) = p.deployed("THERE_NEW", &new, &["--leave-asleep"]);
    p.ask(&stage("3 new: moved asleep"), ok && p.asleep(), "deploy --leave-asleep");
    p.wakes(&stage("3 new"), &new);
    p.compare(&stage("3 new"), &before, &[]);
    p.walk_and_talk(&stage("3 new"), 1, TALK);
    p.out_and_in(&stage("3 new"), 0, 1);
    p.falls_asleep(&stage("3 new"));
    p.history(&stage("3 new"));
    p.done();
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn worlds_moved_asleep() {
    let worlds = [
        ("g", Sleeper::NeverWoken),
        ("g2", Sleeper::Woken),
        ("g3", Sleeper::AsleepAgain),
    ];
    let all = worlds.map(|(tag, how)| (tag, std::thread::spawn(move || sleeper(tag, how))));
    let failed: Vec<&str> = all.into_iter().filter_map(|(tag, t)| t.join().err().map(|_| tag)).collect();
    assert!(failed.is_empty(), "these worlds answered no: {failed:?}");
}

const CHAIR: [i64; 2] = [-30_000, 44_000];
const MAT: [i64; 2] = [-30_000, 48_000];
/// The ends of a walk of 38 m on open ground.
const FAR: [[i64; 2]; 2] = [[-20_000, 26_000], [-20_000, 64_000]];

impl Place {
    /// The switch, with Soul 4 on a long walk to `to` and Soul 5 in the middle of a practice of half a minute as the
    /// world stops. What stood in the log when it had stopped, and what the switch said.
    fn caught(&mut self, stage: &str, back: bool, to: [i64; 2]) -> (bool, Seen) {
        let far = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
        let (new, old, name) = (self.new.clone(), self.old.clone(), self.name.clone());
        let deploy = given("THERE_BIN").join("deploy");
        let kinds = |k: &str| given(k).display().to_string();
        self.let_go();
        let mut args: Vec<String> = [&name[..], &new, "--window-s", "10"].map(String::from).into();
        if back {
            let k = kinds("THERE_OLD_KINDS");
            args = ["rollback", &name, &old, "--from", &new, "--kinds", &k].map(String::from).into();
        } else {
            let dir = self.w.dir.display().to_string();
            let stage = ["entries", "stage", "--dir", &dir, "--kinds", &kinds("THERE_NEW_KINDS")];
            assert!(self.run(&given("THERE_NEW"), &stage).0, "staged");
        }
        let begin = |p: &Place| {
            let mut c = Command::new(&deploy);
            p.env(&mut c).args(&args).stdout(Stdio::piped()).stderr(Stdio::piped());
            c.spawn().unwrap()
        };
        let rehearsals = self.base.join("m/rehearsals");
        let copies = || {
            let all = std::fs::read_dir(&rehearsals).into_iter().flatten().flatten();
            all.filter(|e| e.path().is_dir()).count()
        };
        let was = std::fs::read_to_string(self.base.join("unit/pid")).unwrap();
        // A rehearsal is some seconds of the switch: the two acts begin with it.
        let mut child = (!back).then(|| begin(self));
        let until = Instant::now() + Duration::from_secs(20);
        while !back && copies() == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut both = Vec::new();
        for soul in [4, 5] {
            let mut h = Hand::new(&self.socket, &self.w, self.w.souls[soul]);
            h.sequence = self.away[soul].0;
            match soul {
                4 => h.walk_to(self.w.ground, far),
                _ => h.send("eden:meditate", self.nodes["mat"], BTreeMap::new()),
            }
            self.away[soul] = (h.sequence, None, h.last.clone());
            both.push(h);
        }
        if back {
            std::thread::sleep(Duration::from_secs(5));
            child = Some(begin(self));
        }
        let mut child = child.unwrap();
        let stopped = loop {
            let pid = std::fs::read_to_string(self.base.join("unit/pid")).unwrap_or_default();
            if pid != was {
                break true;
            }
            if child.try_wait().unwrap().is_some() {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        // As the stopped world left its log, before the next build's first word.
        if stopped {
            *self.log_at.borrow_mut() = Some(self.base.join("unit/stopped/log"));
        }
        let state = self.state();
        let caught = Seen {
            rows: (0..self.w.souls.len()).map(|s| self.at(s)).collect(),
            records: self.parts().len(),
            state,
        };
        *self.log_at.borrow_mut() = None;
        let left = caught.rows[4].map(|at| (at.x - far.x).abs().max((at.z - far.z).abs()) / 1000);
        self.ask(
            &format!("{stage}: as the world stopped a Soul was on its walk"),
            stopped && left.is_some_and(|mm| mm > 2000),
            (stopped, left),
        );
        // Neither had an end: what its connection still holds are answers on the way.
        for (soul, h) in [4, 5].into_iter().zip(both) {
            let ended = ends(h);
            self.ask(&format!("{stage}: Soul {soul} had no end by then"), ended.is_empty(), &ended);
        }
        let out = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        for l in said.lines().filter(|l| !l.contains("entries") && !l.contains("put back")) {
            println!("  {}", l.replace(&name, "<world>"));
        }
        self.take_up();
        (out.status.success(), caught)
    }

    /// The act Soul `soul` was in, asked again as a gateway asks it after a restart: one end, and one only.
    fn one_end(&mut self, stage: &str, soul: usize, what: &str) {
        let last = self.hands[soul].last.clone();
        self.hands[soul].send_bytes(last);
        let end = self.end(soul, 90);
        let more = self.end(soul, 3);
        self.ask(
            &format!("{stage}: {what} has one end"),
            end.is_some() && more.is_none(),
            (&end, &more),
        );
        let done = end.as_ref().is_some_and(|g| g.kind == 1);
        self.ask(&format!("{stage}: {what} was done"), done, &end);
    }
}

/// Every end that `h`'s connection still holds.
fn ends(mut h: Hand) -> Vec<Got> {
    let mut out = Vec::new();
    h.s.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    loop {
        let mut len = [0u8; 4];
        if h.s.read_exact(&mut len).is_err() {
            return out;
        }
        let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
        if h.s.read_exact(&mut frame).is_err() {
            return out;
        }
        if let Ok(d) = decode(&frame) {
            let got = read_answer(&d.value);
            if got.kind != 3 {
                out.push(got);
            }
        }
    }
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn acts_under_way_at_the_switch() {
    let library = library("k");
    let mut things = with_a_load();
    things.extend([thing("chair", "camp_chair", CHAIR), thing("mat", "meditation_mat", MAT)]);
    let mut p = Place::new("k", &library, &things, 6, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE k");
    p.answers("0 old", &old);
    p.moving = vec![4, 5];
    let crew = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 3000);
    p.ask("0 old: a crew carries", got.kind == 1, &got);
    p.walk(4, FAR[0]);
    p.walk(5, [MAT[0], MAT[1] - 1500]);
    let bodies = [4, 5].map(|s| p.body(s).unwrap());
    let hands = [p.nodes["crate_a"], crew, bodies[0], bodies[1]];
    let practices = |p: &Place| match p.field("mat", 28) {
        Some(Value::Uint(n)) => n,
        _ => 0,
    };
    let mut from = "0 old";
    for (i, (stage, back)) in [("1 new", false), ("2 old", true), ("3 new", false)].into_iter().enumerate() {
        // One is seated, one holds a bowl, a crew its load.
        p.walk(2, [CHAIR[0], CHAIR[1] + 1500]);
        let got = p.on(2, "eden:sit", "chair");
        let bowl = format!("bowl_{}", i + 1);
        let held = p.fetch(3, i + 1);
        let (chair, seated, holder) = (p.nodes["chair"], p.body(2).unwrap(), p.body(3).unwrap());
        let had = practices(&p);
        let to = FAR[(i + 1) % 2];
        let (ok, before) = p.caught(stage, back, to);
        let on = |id: Id| before.state.nodes.get(&id).and_then(|n| n.parent);
        let was = [on(seated) == Some(chair), on(p.nodes[&bowl]) == Some(holder), on(p.nodes["crate_a"]) == Some(crew)];
        p.ask(
            &format!("{from}: as it stopped one sat, one held a bowl, a crew its load"),
            was == [true; 3],
            (was, &got, &held),
        );
        p.arrived(stage, if back { &old } else { &new }, ok, &before, &hands);
        p.one_end(stage, 4, "the walk under way");
        // Its first row after the switch: where its walk had brought it, neither thrown back nor thrown ahead.
        let rows: Vec<i64> = p.rows_after(before.records, bodies[0]).iter().map(|at| at.z / 1000).collect();
        let left = |z: i64| (z - to[1]).abs();
        let then = before.rows[4].map(|at| at.z / 1000);
        let next = rows.first().copied();
        p.ask(
            &format!("{stage}: the walker goes on from where it was"),
            then.zip(next).is_some_and(|(a, b)| left(b) <= left(a) + 300 && left(b) >= left(a) - 3000),
            (then, next, rows.len()),
        );
        let there = p.at(4).map(|at| (at.x / 1000 - to[0]).abs().max((at.z / 1000 - to[1]).abs()));
        p.ask(&format!("{stage}: the walker is where it was going"), there.is_some_and(|mm| mm < 500), there);
        p.one_end(stage, 5, "the practice under way");
        let now = practices(&p);
        p.ask(&format!("{stage}: the practice counted once"), now == had + 1, (had, now));
        let got = p.act(2, "eden:rise", None, BTreeMap::new());
        let on = p.state().nodes.get(&seated).and_then(|n| n.parent);
        p.ask(&format!("{stage}: the seated Soul gets up"), got.kind == 1 && on != Some(chair), &got);
        let got = p.on(3, "hands:set-down", &bowl);
        let on = p.put(&bowl).0;
        p.ask(&format!("{stage}: the bowl is set down"), got.kind == 1 && on != Some(holder), &got);
        p.holds_on(stage, 0, crew, "crate_a");
        p.walk_and_talk(stage, 3, TALK);
        if back {
            p.once_more(stage, &old, &hands, Some((0, crew, "crate_a")));
        }
        from = stage;
    }
    p.healthy("3 new", Some(0));
    p.history("3 new");
    p.done();
}

/// A world the release before the earlier one made and played: through the earlier release (`straight` false), or
/// straight to the new build as one that slept through that release is moved.
fn from_the_release_before(tag: &str, straight: bool) {
    let library = given("THERE_OUT").join(format!("{tag}-library"));
    copy_all(&given("THERE_FIRST_KINDS"), &library);
    std::fs::write(library.join("crate.json"), crate_entry().to_json()).unwrap();
    let mut p = Place::seeded("THERE_FIRST", tag, &library, &with_a_load(), 4, &[]);
    let (first, old, new) = (p.first.clone(), p.old.clone(), p.new.clone());
    println!("SCENE {tag}");
    let began = p.parts().len();
    p.answers("0 first", &first);
    p.out_and_in("0 first", 2, 1);
    p.walk_and_talk("0 first", 3, TALK);
    let crew = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 4000);
    p.ask("0 first: a crew carries", got.kind == 1, &got);
    let wrote = p.parts().len() - began;
    p.answers("0 first, played", &first);
    p.ask("0 first: that build wrote to its log", wrote > 100, wrote);
    let hands = [p.nodes["crate_a"], crew];
    let way: &[(&str, char)] = match straight {
        true => &[("1 new", 'n')],
        false => &[("1 old", 'o'), ("2 new", 'n'), ("3 old", 'b'), ("4 new", 'n')],
    };
    for (stage, to) in way {
        let before = p.seen_still();
        let ok = match to {
            'o' => p.switched(|p| p.deployed("THERE_OLD", &p.old, &[]).0),
            'b' => p.back(),
            _ => p.forward(),
        };
        p.arrived(stage, if *to == 'n' { &new } else { &old }, ok, &before, &hands);
        p.walk_and_talk(stage, 3, TALK);
        p.out_and_in(stage, 2, 1);
        p.holds_on(stage, 0, crew, "crate_a");
        if *to == 'b' {
            p.entries_after_the_way_back(stage);
            p.leaves_none_out(stage);
            p.once_more(stage, &old, &hands, Some((0, crew, "crate_a")));
        }
        p.history(stage);
        p.healthy(stage, if *to == 'n' { Some(0) } else { None });
    }
    p.done();
}

/// A world of the release before that sleeps when the new build comes, moved asleep and taken back asleep: the earlier
/// build is the first to wake it. `through`: it slept through the earlier release too, moved asleep and never woken
/// there; else it was moved awake to that one and fell asleep on it.
fn asleep_from_the_release_before(tag: &str, through: bool) {
    let library = given("THERE_OUT").join(format!("{tag}-library"));
    copy_all(&given("THERE_FIRST_KINDS"), &library);
    std::fs::write(library.join("crate.json"), crate_entry().to_json()).unwrap();
    let mut p = Place::seeded("THERE_FIRST", tag, &library, &chests_and_bowls(), 2, &[]);
    let (first, old, new) = (p.first.clone(), p.old.clone(), p.new.clone());
    println!("SCENE {tag}");
    let stage = |s: &str| format!("{tag} {s}");
    p.let_it_sleep();
    p.switched(Place::restart);
    p.answers(&stage("0 first"), &first);
    p.out_and_in(&stage("0 first"), 0, 1);
    p.walk_and_talk(&stage("0 first"), 1, TALK);
    let starts = |p: &Place| {
        let log = std::fs::read_to_string(p.base.join("unit/log")).unwrap();
        log.lines().filter(|l| *l == "unit: start").count()
    };
    let moves = |p: &mut Place, at: &str, which: &str, hash: &str| {
        let (ok, said) = p.deployed(which, hash, &["--leave-asleep"]);
        p.ask(
            &format!("{at}: moved asleep"),
            ok && said.lines().any(|l| l == "MovedAsleep") && p.asleep(),
            said.lines().last(),
        );
        p.pinned_to(at, hash);
    };
    let (before, began) = if through {
        let before = p.falls_asleep(&stage("0 first"));
        let began = starts(&p);
        moves(&mut p, &stage("1 old, asleep"), "THERE_OLD", &old);
        (before, began)
    } else {
        let before = p.seen_still();
        let ok = p.switched(|p| p.deployed("THERE_OLD", &p.old, &[]).0);
        p.arrived(&stage("1 old"), &old, ok, &before, &[]);
        p.walk_and_talk(&stage("1 old"), 1, TALK);
        p.out_and_in(&stage("1 old"), 0, 1);
        let before = p.falls_asleep(&stage("1 old"));
        (before, starts(&p))
    };
    moves(&mut p, &stage("2 new, asleep"), "THERE_NEW", &new);
    p.would_leave_out(&stage("2 new, asleep"));
    let moved = entries_in(&[p.w.dir.join("entries")]);
    let ok = p.rolled_back(&["--leave-asleep"]);
    p.ask(&stage("3 old: taken back asleep"), ok && p.asleep(), "deploy rollback");
    p.pinned_to(&stage("3 old, asleep"), &old);
    p.entries_after_the_way_back(&stage("3 old"));
    p.gives_back(&stage("3 old"), &moved);
    let now = starts(&p);
    p.ask(&stage("3 old: nothing has started it since it slept"), now == began, (began, now));
    p.wakes(&stage("3 old"), &old);
    p.leaves_none_out(&stage("3 old"));
    p.compare(&stage("3 old"), &before, &[]);
    p.walk_and_talk(&stage("3 old"), 1, TALK);
    p.out_and_in(&stage("3 old"), 0, 1);
    p.once_more(&stage("3 old"), &old, &[], None);
    let before = p.falls_asleep(&stage("3 old, played"));
    moves(&mut p, &stage("4 new, asleep"), "THERE_NEW", &new);
    p.wakes(&stage("4 new"), &new);
    p.compare(&stage("4 new"), &before, &[]);
    p.walk_and_talk(&stage("4 new"), 1, TALK);
    p.out_and_in(&stage("4 new"), 0, 1);
    p.falls_asleep(&stage("4 new"));
    p.history(&stage("4 new"));
    p.done();
}

#[test]
#[ignore = "needs three builds: v2/tools/ops/tests/there-and-back.sh with THERE_FIRST"]
fn worlds_of_the_release_before() {
    let all = ["h", "h2", "g4", "g5"].map(|tag| {
        let run = move || match tag {
            "g4" | "g5" => asleep_from_the_release_before(tag, tag == "g4"),
            _ => from_the_release_before(tag, tag == "h2"),
        };
        (tag, std::thread::spawn(run))
    });
    let failed: Vec<&str> = all.into_iter().filter_map(|(tag, t)| t.join().err().map(|_| tag)).collect();
    assert!(failed.is_empty(), "these worlds answered no: {failed:?}");
}

/// The words the world keeps, damaged on its disk while the earlier build runs: whichever way the switch ends, the
/// world serves and is one of the two builds whole.
/// What was said in a world, and the file that keeps it.
struct Words {
    file: PathBuf,
    said: Vec<String>,
}

impl Words {
    /// Where a thing said lies in the file.
    fn lies(&self, said: &str) -> Option<usize> {
        let (all, said) = (std::fs::read(&self.file).unwrap_or_default(), format!("said {said}"));
        all.windows(said.len()).position(|w| w == said.as_bytes())
    }

    fn gone(&self) -> Vec<String> {
        self.said.iter().filter(|w| self.lies(w).is_none()).cloned().collect()
    }
}

/// A world on the earlier build in which four things were said, the first record of their file then damaged: its
/// length runs past the file's end, with whole records after it. The first record's own words are not counted.
fn with_a_damaged_word(tag: &str) -> (Place, Words) {
    use std::os::unix::fs::FileExt;
    let library = library(tag);
    let mut p = Place::new(tag, &library, &chests_and_bowls(), 2, &[]);
    let old = p.old.clone();
    println!("SCENE {tag}");
    let stage = format!("{tag} 0 old");
    p.answers(&stage, &old);
    let said: Vec<String> = ["a", "b", "c", "d"].map(|n| format!("{stage} {n}")).into();
    for w in &said {
        p.walk_and_talk(w, 1, TALK);
    }
    std::thread::sleep(Duration::from_secs(2));
    let mut words = Words { file: p.w.dir.join("log.text/text"), said };
    let head = std::fs::read(&words.file).unwrap();
    let first = 8 + u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
    let had: Vec<_> = words.said.iter().map(|w| words.lies(w)).collect();
    let after: Vec<String> =
        words.said.iter().filter(|w| words.lies(w).is_some_and(|at| at >= first)).cloned().collect();
    p.ask(
        &format!("{stage}: all that was said is in the words' file, whole records after the first"),
        had.iter().all(Option::is_some) && after.len() >= 3,
        (first, &had),
    );
    words.said = after;
    let f = std::fs::OpenOptions::new().read(true).write(true).open(&words.file).unwrap();
    let mut b = [0u8; 1];
    f.read_exact_at(&mut b, 1).unwrap();
    f.write_all_at(&[b[0] ^ 0x40], 1).unwrap();
    f.sync_all().unwrap();
    (p, words)
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_world_with_a_damaged_word() {
    // Without any switch: what the earlier build itself loses as it starts again on the same damage.
    let (mut p, words) = with_a_damaged_word("t2");
    let old = p.old.clone();
    let before = p.seen_still();
    let ok = p.switched(Place::restart);
    p.arrived("t2 1 old, started again", &old, ok, &before, &[]);
    let alone = words.gone().len();
    println!("SEEN t2: the earlier build started again, no switch: {alone} of {} things said are gone", words.said.len());
    p.done();

    let (mut p, mut words) = with_a_damaged_word("t");
    let (old, new) = (p.old.clone(), p.new.clone());
    let before = p.seen_still();
    let mut said = String::new();
    p.switched(|p| {
        said = p.deployed("THERE_NEW", &p.new, &[]).1;
        true
    });
    let kept = said.lines().any(|l| l == "Kept");
    let went_back = said.lines().any(|l| l.starts_with("RolledBack"));
    println!("SEEN the switch ended: kept {kept}, taken back by itself {went_back}");
    p.ask("t 1: the switch is kept, or taken back by itself", kept || went_back, said.lines().last());
    p.answers("t 1", if kept { &new } else { &old });
    p.compare("t 1", &before, &[]);
    let lost = words.gone();
    p.ask("t 1: nothing said is gone but the damaged one", lost.is_empty(), (&lost, words.said.len()));
    let no_more = "no more is gone than the earlier build loses by itself";
    if !kept {
        p.ask(&format!("t 1, taken back: {no_more}"), lost.len() <= alone, (lost.len(), alone));
    }
    words.said.retain(|w| !lost.contains(w));
    p.walk_and_talk("t 1", 1, TALK);
    words.said.push("t 1".into());
    if kept {
        let before = p.seen_still();
        let ok = p.back();
        p.arrived("t 2 old", &old, ok, &before, &[]);
        let lost = words.gone();
        p.ask("t 2 old: nothing said is gone", lost.is_empty(), (&lost, words.said.len()));
        let older = lost.iter().filter(|w| *w != "t 1").count();
        p.ask(&format!("t 2 old: {no_more}"), older <= alone, (older, alone));
        words.said.retain(|w| !lost.contains(w));
        p.walk_and_talk("t 2 old", 1, TALK);
        words.said.push("t 2 old".into());
        p.once_more("t 2 old", &old, &[], None);
        let lost = words.gone();
        p.ask("t 2 old, started again: nothing said is gone", lost.is_empty(), (&lost, words.said.len()));
    }
    p.done();
}

/// No room for a rehearsal: refused before anything is copied, the world untouched; with room again it goes.
#[test]
#[ignore = "needs a small disk at THERE_OUT/s: v2/tools/ops/tests/there-and-back.sh"]
fn a_disk_with_no_room() {
    let library = library("s");
    let mut p = Place::new("s", &library, &chests_and_bowls(), 2, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE s");
    p.answers("0 old", &old);
    p.walk_and_talk("0 old", 1, TALK);
    let filler = p.base.join("filler");
    let fill = r#"free=$(df --output=avail -B1 "$(dirname "$1")" | tail -1); n=$((free - (1 << 30) + (1 << 20)))
        [ "$n" -le 0 ] || fallocate -l "$n" "$1"; df -B1 --output=size,avail "$(dirname "$1")" | tail -1"#;
    let out = Command::new("bash").args(["-c", fill, "_"]).arg(&filler).output().unwrap();
    println!("  the disk, size and free: {}", String::from_utf8_lossy(&out.stdout).trim());
    let before = p.seen_still();
    let starts = |p: &Place| {
        let log = std::fs::read_to_string(p.base.join("unit/log")).unwrap();
        log.lines().filter(|l| *l == "unit: start").count()
    };
    let had = starts(&p);
    let own = p.digest();
    let (ok, said) = p.deployed("THERE_NEW", &new, &[]);
    p.ask("1: refused for want of room", !ok && said.contains("no-room"), said.lines().last());
    // Its folder for the copy is made before it looks at the room.
    let (mut copied, mut stack) = (Vec::new(), vec![p.base.join("m/rehearsals")]);
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.path().is_dir() {
                true => stack.push(e.path()),
                false => copied.push(e.file_name()),
            }
        }
    }
    p.ask("1: nothing was copied", copied.is_empty(), copied.len());
    p.ask("1: the world was not restarted, its entries are its own", starts(&p) == had && p.digest() == own, had);
    p.answers("1 still old", &old);
    p.compare("1 still old", &before, &[]);
    p.walk_and_talk("1 still old", 1, TALK);
    std::fs::remove_file(&filler).unwrap();
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("2 new, with room", &new, ok, &before, &[]);
    p.walk_and_talk("2 new, with room", 1, TALK);
    p.done();
}

// ---- worlds an older build made, turned to tiles in blocks (#10197)

use replica::edit::wire::{Asked, VERB, parameters_of};
use replica::edit::{Op, Ref};
use sim::ground::scene::F_TILES;

/// Tiles of 64 m a side: 20 by 20 of them are 8.4 MB.
const SIDE_M: i64 = 64;

fn heights(tx: i64, tz: i64, more: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(65 * 65 * 4);
    for j in 0..=SIDE_M {
        for i in 0..=SIDE_M {
            let (x, z) = (tx * SIDE_M + i, tz * SIDE_M + j);
            // Level where the things stand, then hills of up to 3 m whose every height is another.
            let far = (x.abs().max(z.abs()) - 100).clamp(0, 60);
            let h = ((x * 7919 + z * 104_729).rem_euclid(97) + 1450 + (x / 9 + z / 7).rem_euclid(1400)) * far / 60;
            out.extend(i32::try_from(h + more).unwrap().to_le_bytes());
        }
    }
    out
}

fn tile(tx: i64, tz: i64, more: i64) -> Value {
    let classes = vec![(tx.rem_euclid(3)) as u8; (SIDE_M * SIDE_M) as usize];
    Value::Array(vec![
        int(tx),
        int(tz),
        Value::Bytes(heights(tx, tz, more)),
        Value::Bytes(classes),
    ])
}

fn base64_of(b: &[u8]) -> String {
    const D: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            match k <= c.len() {
                true => out.push(D[(n >> (18 - 6 * k)) as usize & 63] as char),
                false => out.push('='),
            }
        }
    }
    out
}

fn side_of(tag: &str) -> i64 {
    if tag.starts_with('r') { 20 } else { 4 }
}

/// The facts with a ground of its own: `side` by `side` tiles about the middle.
fn with_ground(text: String, tag: &str) -> String {
    let half = side_of(tag) / 2;
    let mut tiles = Vec::new();
    for tz in -half..half {
        for tx in -half..half {
            let Value::Array(t) = tile(tx, tz, 0) else { unreachable!() };
            let (Value::Bytes(h), Value::Bytes(c)) = (&t[2], &t[3]) else { unreachable!() };
            tiles.push(format!(
                r#"{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{}"}}"#,
                base64_of(h),
                base64_of(c)
            ));
        }
    }
    let ground = format!(r#""ground":{{"tileM":{SIDE_M},"tiles":[{}]}}"#, tiles.join(","));
    assert!(!text.contains("\"ground\":{"), "it has one");
    let (all, end) = text.rsplit_once('}').unwrap();
    assert!(end.trim().is_empty());
    format!("{all},{ground}}}")
}

/// An answer to a creator: its kind, its reason and words, and the version it names.
#[derive(Debug)]
struct Said {
    kind: u64,
    why: String,
    version: u64,
}

struct God {
    s: UnixStream,
    sequence: u64,
    planned: u64,
}

const GOD: u8 = 0xc3;

impl Place {
    fn store(&self) -> directoryd::directory::s3::S3 {
        directoryd::directory::s3::S3::from_url(&self.stand_in.url("souls"), |k| {
            if k == "AWS_ACCESS_KEY_ID" { KEY_ID.into() } else { String::new() }
        })
        .unwrap()
    }

    /// The world's one creator, named in the directory as a created world's is.
    fn has_a_creator(&self) {
        use directoryd::accounts::principal_text;
        use directoryd::directory::store::{Store, When};
        let id = Id::new(Scope([GOD; 16]), 1).unwrap();
        let header = std::fs::read(self.w.dir.join("header")).unwrap();
        let zone = replica::effects::Header::read(&header).unwrap().zone;
        let lineage = self.w.root.scope().0;
        let row = format!(
            "{{\"worlds\": [{{\"name\": \"g1e\", \"label\": \"G1e\", \"template\": \"eden\", \"lineage\": \"{}\", \
             \"zone\": \"{}\", \"creator\": \"{}\", \"made\": 0}}]}}",
            to_hex(&lineage),
            principal_text(zone),
            principal_text(id)
        );
        let store = self.store();
        store.put("world-list", row.as_bytes(), When::Absent).expect("the list");
        let name = directoryd::worlds::create::NameRecord {
            name: "g1e".into(),
            lineage,
            zone,
            creator: id,
            source: [0; 16],
        };
        let key = directoryd::worlds::create::NameRecord::key("g1e");
        store.put(&key, &name.to_bytes().unwrap(), When::Absent).expect("the name record");
    }

    fn god(&self) -> God {
        let s = connect_socket(&self.socket);
        s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
        // Each connection of a creator numbers on from the last.
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let sequence = N.fetch_add(100_000, std::sync::atomic::Ordering::Relaxed);
        God { s, sequence, planned: 0 }
    }

    fn edit(&self, g: &mut God, asked: &Asked) -> Said {
        let id = Id::new(Scope([GOD; 16]), 1).unwrap();
        loop {
            g.sequence += 1;
            let i = Intent {
                actor: Actor::Creator(id),
                verb: Name::new(VERB).unwrap(),
                target: None,
                parameters: parameters_of(asked),
                sequence: g.sequence,
                basis: basis(self.w.root.scope(), g.planned),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            let bytes = encode(&i.to_value()).unwrap();
            g.s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes()).unwrap();
            g.s.write_all(&bytes).unwrap();
            let mut len = [0u8; 4];
            g.s.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            g.s.read_exact(&mut frame).expect("an answer");
            let v = decode(&frame).unwrap().value;
            let got = read_answer(&v);
            let Value::Map(f) = &v else { unreachable!() };
            let version = match f.get(&1) {
                Some(Value::Array(a)) => match a.get(3) {
                    Some(Value::Uint(n)) => *n,
                    _ => 0,
                },
                _ => 0,
            };
            g.planned = g.planned.max(version);
            if !got.why.starts_with("edit.stale") {
                return Said { kind: got.kind, why: got.why, version };
            }
        }
    }

    fn land(&self, rows: Vec<Value>) -> Asked {
        let node = Ref::Node(self.w.ground);
        Asked::Batch(vec![Op::Rows { node, field: F_TILES, rows }], None)
    }

    /// The bytes of its log.
    fn log_bytes(&self) -> u64 {
        std::fs::metadata(self.w.dir.join("log")).unwrap().len()
    }

    /// A tile's land is changed, `more` higher; how long until the answer and what the log grew by.
    fn dig(&mut self, stage: &str, more: i64) {
        let mut g = self.god();
        let far = side_of(self.tag()) / 2 - 1;
        let (was, t0) = (self.log_bytes(), Instant::now());
        let got = self.edit(&mut g, &self.land(vec![tile(far, far, more)]));
        let took = t0.elapsed();
        std::thread::sleep(Duration::from_millis(1500));
        let grew = self.log_bytes() - was;
        self.ask(&format!("{stage}: a creator changes land"), got.kind == 1, (&got, took, grew));
    }

    fn undo(&mut self, stage: &str) {
        let mut g = self.god();
        let got = self.edit(&mut g, &Asked::Undo);
        self.ask(&format!("{stage}: and takes it back"), got.kind == 1, &got);
    }

    /// Land for a town: `columns` of the ground's own width laid beside it, 60 tiles an edit; how many edits were taken
    /// and the refusal of the next, if any.
    fn lay(&mut self, stage: &str, columns: i64) -> (usize, Option<Said>) {
        let half = side_of(self.tag()) / 2;
        let mut all = Vec::new();
        for tx in half..half + columns {
            for tz in -half..half {
                all.push(tile(tx, tz, 0));
            }
        }
        let bytes: usize = all.len() * (65 * 65 * 4 + 64 * 64);
        let mut g = self.god();
        let (mut taken, mut longest, t0) = (0, Duration::ZERO, Instant::now());
        for rows in all.chunks(60) {
            let t = Instant::now();
            let got = self.edit(&mut g, &self.land(rows.to_vec()));
            longest = longest.max(t.elapsed());
            if got.kind != 1 {
                println!("SEEN {stage}: {taken} edits taken, then {got:?}");
                return (taken, Some(got));
            }
            taken += 1;
            // Such an edit fills the archive's object, and the log is cut soon after.
            self.keep();
        }
        println!(
            "SEEN {stage}: {} tiles more, {bytes} bytes, in {taken} edits and {:?}, the slowest {longest:?}",
            all.len(),
            t0.elapsed()
        );
        (taken, None)
    }

    fn take_back(&mut self, stage: &str, edits: usize) {
        let mut g = self.god();
        let t0 = Instant::now();
        let no: Vec<Said> =
            (0..edits).map(|_| (self.edit(&mut g, &Asked::Undo), self.keep()).0).filter(|s| s.kind != 1).collect();
        if self.whole {
            // What of it a world in one piece can still undo is not this step's to say.
            println!("SEEN {stage}: of {edits} edits all but {} are taken back: {no:?}", no.len());
            return;
        }
        self.ask(&format!("{stage}: {edits} edits are taken back"), no.is_empty(), (&no, t0.elapsed()));
    }

    fn tag(&self) -> &str {
        self.base.file_name().unwrap().to_str().unwrap()
    }

    fn tiles_command(&self, more: &[&str]) -> (bool, String) {
        let mut args = vec!["tiles", self.name.as_str()];
        args.extend(more);
        self.run(&given("THERE_BIN").join("deploy"), &args)
    }

    /// Every field of every thing is what `before` had, but for the word that the tiles are in blocks and what the
    /// running world writes of its hour, light and weather; bodies' rows are asked by [`Place::compare`].
    fn nothing_else(&mut self, stage: &str, before: &State, hands: &[Id]) {
        let after = self.state();
        self.the_same(stage, before, &after, hands);
    }

    fn the_same(&mut self, stage: &str, before: &State, after: &State, hands: &[Id]) {
        use replica::{sky, time};
        let of_time = [
            time::F_CLOCK_WORLD, time::F_CLOCK_REAL, time::F_CLOCK_RATE, sky::F_LIGHT, sky::F_LIGHT_NEXT,
            sky::F_DATE, sky::F_WEEKDAY, sky::F_DAY_NEXT, sky::F_WEATHER, sky::F_CLOUD, sky::F_RAIN, sky::F_WIND,
            sky::F_WEATHER_NEXT, sky::F_STRIKE,
        ];
        let mut other = Vec::new();
        for (id, b) in &before.nodes {
            if hands.contains(id) {
                continue;
            }
            let Some(a) = after.nodes.get(id) else {
                other.push(format!("{} is gone", self.name_of(*id)));
                continue;
            };
            let keys: std::collections::BTreeSet<u64> = b.fields.keys().chain(a.fields.keys()).copied().collect();
            for k in keys {
                let passes = *id == self.w.root && (k == replica::tree::F_IN_BLOCKS || of_time.contains(&k));
                if !passes && a.fields.get(&k) != b.fields.get(&k) {
                    other.push(format!("{} field {k}", self.name_of(*id)));
                }
            }
        }
        let (many, tiles) = (before.nodes.len(), self.ground(before));
        self.ask(
            &format!("{stage}: every field of {many} things, {} bytes of ground among them, is the same", tiles.1),
            other.is_empty(),
            &other,
        );
    }

    /// The world rebuilt from its store alone, as after a lost machine (`ops world-restore`): its log is the world's own,
    /// and the build `which` names starts on it by itself, with no store, and has the world as it is; or, where it is not
    /// to (`reads` not), what it does is only said.
    fn restored(&mut self, stage: &str, which: &str, reads: bool, hands: &[Id]) {
        let before = self.seen_still();
        // What was written last is shipped within seconds.
        std::thread::sleep(Duration::from_secs(12));
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = self.base.join(format!("rs{n}"));
        let (dir, store) = (to.display().to_string(), self.stand_in.url("souls"));
        let args = ["world-restore", self.name.as_str(), "--to", &dir, "--store", &store];
        let (ok, said) = self.run(&given("THERE_BIN").join("ops"), &args);
        self.ask(&format!("{stage}: it is rebuilt from its store"), ok, said.lines().last());
        if !ok {
            return;
        }
        self.keep();
        let found = sim::log::look(&to.join("log")).expect("the rebuilt log reads");
        let (first, end) = (found.first, found.first + found.records.len() as u64);
        let same = (first..).zip(&found.records).all(|(n, r)| self.kept.borrow().get(&n).is_none_or(|k| k == r));
        self.ask(
            &format!("{stage}: its records are the world's, all of those that were there before"),
            same && end >= before.records as u64,
            (first, end, before.records),
        );
        let socket = self.base.join(format!("run/rs{n}.sock"));
        let log = std::fs::File::create(self.base.join(format!("rs{n}.log"))).unwrap();
        let mut child = Command::new(given(which))
            .args(["serve", "--dir"])
            .arg(&to)
            .arg("--socket")
            .arg(&socket)
            .args(["--machine", "other"])
            .env("BRAIN_MODE", "fake")
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(120);
        let mut up = false;
        while !up && Instant::now() < until && child.try_wait().unwrap().is_none() {
            up = UnixStream::connect(&socket).is_ok();
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(5));
        let ended = child.try_wait().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        let said = std::fs::read_to_string(self.base.join(format!("rs{n}.log"))).unwrap_or_default();
        let last: Vec<&str> = said.lines().rev().take(4).collect();
        let step = std::fs::read_to_string(to.join("tiles.step")).unwrap_or_default();
        println!("SEEN {stage}: {which} on it: up {up}, ended {ended:?}, tiles.step {step:?}, last words {last:?}");
        if !reads {
            return;
        }
        self.ask(&format!("{stage}: {which} serves it"), up && ended.is_none(), ended);
        let found = sim::log::look(&to.join("log")).expect("its log reads");
        let mut all = self.kept.borrow().clone();
        let _ = all.split_off(&found.first);
        all.extend((found.first..).zip(found.records));
        let parts = all.values().filter(|r| !sim::recorder::is_input(r));
        let parts: Vec<_> = parts.map(|r| replica::effects::Part::read(r).unwrap()).collect();
        let is = self.copy(&parts).tree().to_state();
        self.the_same(&format!("{stage}: rebuilt"), &before.state, &is, hands);
        let _ = std::fs::remove_dir_all(&to);
    }

    /// The copy put in place of a world that no build can serve, by the runbook's words; `old` goes on with it. What of
    /// `now` is not in it is said.
    fn the_copy_by_the_runbook(&mut self, stage: &str, then: &Seen, now: &Seen, hands: &[Id]) {
        let unit = format!("worldd@{}.service", self.name);
        self.let_go();
        assert!(self.systemctl(&["stop", &unit]).status().unwrap().success());
        let list = |d: &Path| {
            let mut all: Vec<_> =
                std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };
        let dir = self.w.dir.clone();
        println!("SEEN {stage}: the folder has {:?}", list(&dir));
        println!("SEEN {stage}: the copy has {:?}", list(&dir.join("before-blocks")));
        let aside = self.base.join("aside");
        std::fs::rename(&dir, &aside).unwrap();
        copy_all(&aside, &dir);
        for gone in [
            "log", "log.cut", "checkpoints", "views", "tiles.step", "before-blocks", "history", "history.pending",
            "stream-backup",
        ] {
            let at = dir.join(gone);
            let _ = if at.is_dir() { std::fs::remove_dir_all(&at) } else { std::fs::remove_file(&at) };
        }
        for one in list(&aside.join("before-blocks")).iter().filter(|n| *n != "copy.json") {
            let (from, to) = (aside.join("before-blocks").join(one), dir.join(one));
            if from.is_dir() {
                let _ = std::fs::remove_dir_all(&to);
                copy_all(&from, &to);
            } else {
                std::fs::copy(&from, &to).unwrap();
            }
        }
        std::fs::write(dir.join("generation"), "20261225T000000Z\n").unwrap();
        let copied = sim::log::look(&dir.join("log")).expect("the copy's log reads");
        let _ = self.kept.borrow_mut().split_off(&(copied.first + copied.records.len() as u64));
        println!("SEEN {stage}: its log begins at record {}", copied.first);
        let old = self.old.clone();
        if copied.first > 0 {
            // Its first records are in the store's old place alone, and a claim in a fresh one starts at 0.
            let (ok, said) = self.run(&given("THERE_BIN").join("supervisor"), &["pin", &self.name, &old]);
            assert!(ok, "pinned: {said}");
            let _ = self.systemctl(&["restart", &unit]).status();
        } else {
            self.pin(&old);
        }
        self.w.dir = dir;
        self.moments.clear();
        if copied.first > 0 {
            std::thread::sleep(Duration::from_secs(8));
            let log = std::fs::read_to_string(self.base.join("unit/log")).unwrap_or_default();
            let last = log.lines().rev().find(|l| l.starts_with("worldd serve: ")).map(str::to_owned);
            println!("SEEN {stage}: a copy whose log was cut does not serve in a fresh place: {last:?}");
            let refused = last.is_some_and(|l| l.contains("restart-gap"));
            self.ask(&format!("{stage}: of a world whose log was cut it is refused by name, as the runbook says"), refused, "");
            let _ = self.systemctl(&["stop", &unit]).status();
            return;
        }
        self.take_up();
        self.lost.borrow_mut().clear();
        self.answers(stage, &old);
        let is = self.seen_still();
        self.the_same(&format!("{stage}: as it stood at the turn"), &then.state, &is.state, hands);
        let less = now.records.saturating_sub(is.records);
        let gone: Vec<_> = now.state.nodes.keys().filter(|id| !is.state.nodes.contains_key(id)).collect();
        println!("SEEN {stage}: {less} records and {} things made since are not in it", gone.len());
        self.walk_and_talk(stage, self.w.souls.len() - 1, TALK);
        // A world whose log was cut has no archive from there on.
        self.only_seen = copied.first > 0;
        self.history(stage);
        self.healthy(stage, None);
        self.only_seen = false;
    }

    /// How many tiles the ground of `state` has, their bytes and their hash.
    fn ground(&self, state: &State) -> (usize, usize, String) {
        match state.nodes[&self.w.ground].fields.get(&F_TILES) {
            Some(v @ Value::Array(rows)) => {
                let b = encode(v).unwrap();
                (rows.len(), b.len(), to_hex(&replica::ids::sha256(&b)[..8]))
            }
            _ => (0, 0, String::new()),
        }
    }

    fn health_of(&self, k: &str) -> String {
        let text = std::fs::read_to_string(self.w.dir.join("health.json")).unwrap_or_default();
        let v = json::parse(&text).unwrap_or(json::Value::Null);
        v.get(k).map_or_else(|| "nothing".into(), json::Value::to_json)
    }

    /// The memory its process has held at once at most, bytes.
    fn peak(&self) -> String {
        let pid = std::fs::read_to_string(self.base.join("unit/pid")).unwrap_or_default();
        let said = std::fs::read_to_string(format!("/proc/{}/status", pid.trim())).unwrap_or_default();
        said.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("unknown").to_owned()
    }
}

/// A world the older build made, with a creator, Souls that act, a load in a crew's hands and changed land: to the new
/// build and back with nothing asked, then turned; it is the same world, plays on, takes the land of a town and gives it
/// back, starts again, and is no older build's any more; turned back it is one again, with all that was done since.
fn turned(tag: &str) {
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    let real = tag.starts_with('r');
    println!("SCENE {tag}: ground {:?}", p.ground(&p.state()));
    p.has_a_creator();
    p.switched(Place::restart);
    p.answers("0 old", &old);
    p.walk_and_talk("0 old", 11, TALK);
    p.dig("0 old", 700);
    let crew = p.lift([0, 1], "crate_a", A);
    let got = p.carry(0, 4000);
    p.ask("0 old: a crew carries", got.kind == 1, &got);
    p.history("0 old");
    let hands = [p.nodes["crate_a"], crew];

    // Nothing asked: as today, and back.
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("1 new", &new, ok, &before, &hands);
    p.nothing_else("1 new", &before.state, &hands);
    p.holds_on("1 new", 0, crew, "crate_a");
    p.dig("1 new", 900);
    p.undo("1 new");
    if real {
        let (edits, no) = p.lay("1 new, the ground in one piece", 60);
        println!("SEEN 1 new: a town's land on a ground in one piece ends with {no:?}");
        p.whole = true;
        p.take_back("1 new", edits);
        p.whole = false;
    }
    let before = p.seen_still();
    let ok = p.back();
    p.arrived("2 old", &old, ok, &before, &hands);
    p.nothing_else("2 old", &before.state, &hands);
    p.dig("2 old", 800);
    p.holds_on("2 old", 0, crew, "crate_a");
    p.healthy("2 old", None);
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("3 new", &new, ok, &before, &hands);
    p.history("3 new");
    p.holds_on("3 new", 0, crew, "crate_a");

    let (ok, said) = p.tiles_command(&[]);
    p.ask("3 new: it says one piece", ok && said.contains("in one piece"), said.lines().next());
    let before = p.seen_still();
    println!("SEEN 3 new: ground {:?}, its process at most {}", p.ground(&before.state), p.peak());
    let (mut said, t0) = (String::new(), Instant::now());
    let ok = p.switched(|p| {
        let (ok, all) = p.tiles_command(&["--into-blocks", "--window-s", "10"]);
        said = all;
        ok
    });
    println!("SEEN 4 turned: the command took {:?}; its process at most {}", t0.elapsed(), p.peak());
    p.ask("4 turned: the command says so", said.contains("Turned. The world was away for"), said.lines().last());
    p.arrived("4 turned", &new, ok, &before, &hands);
    p.nothing_else("4 turned", &before.state, &hands);
    println!("SEEN 4 turned: ticks {}", p.health_of("ticks"));
    println!("SEEN 4 turned: tiles {}", p.health_of("tiles"));
    let (_, said) = p.tiles_command(&[]);
    p.ask("4 turned: it says blocks", said.contains("in blocks"), said);
    p.holds_on("4 turned", 0, crew, "crate_a");
    p.walk_and_talk("4 turned", 11, TALK);
    p.history("4 turned");
    p.healthy("4 turned", Some(0));
    p.dig("4 turned", 1000);

    let before = p.seen_still();
    let (edits, no) = p.lay("4 turned", if real { 60 } else { 8 });
    p.ask("4 turned: a town's land is taken whole", no.is_none(), (edits, no));
    println!("SEEN 4 turned: with it {:?}, its process at most {}", p.ground(&p.state()), p.peak());
    println!("SEEN 4 turned: ticks {}", p.health_of("ticks"));
    p.take_back("4 turned", edits);
    p.compare("4 turned, land laid and taken back", &before, &[]);
    p.nothing_else("4 turned, land laid and taken back", &before.state, &[]);

    let went = p.rolled_back(&[]);
    p.ask("5: a rollback is refused", !went, went);
    p.answers("5", &new);
    let before = p.seen_still();
    let ok = p.switched(Place::restart);
    p.arrived("6 started again", &new, ok, &before, &hands);
    p.nothing_else("6 started again", &before.state, &hands);
    p.dig("6 started again", 1100);
    p.walk_and_talk("6 started again", 11, TALK);
    if real {
        // Too large for one piece: refused before the world is asked, and it plays on.
        let (edits, no) = p.lay("6 with the land", 60);
        p.ask("6 with the land: taken whole", no.is_none(), no);
        let (ok, said) = p.tiles_command(&["--into-one-piece", "--window-s", "10"]);
        p.ask("6 with the land: not turned back", !ok && said.contains("tiles.too-large"), said.lines().last());
        p.answers("6 with the land", &new);
        p.take_back("6 with the land", edits);
    }

    // Back into one piece, and the older build has it again with all that was done since.
    let before = p.seen_still();
    let (mut said, t0) = (String::new(), Instant::now());
    let ok = p.switched(|p| {
        let (ok, all) = p.tiles_command(&["--into-one-piece", "--window-s", "10"]);
        said = all;
        ok
    });
    println!("SEEN 7 turned back: the command took {:?}; its process at most {}", t0.elapsed(), p.peak());
    p.ask("7 turned back: the command says so", said.contains("Turned. The world was away for"), said.lines().last());
    p.arrived("7 turned back", &new, ok, &before, &hands);
    p.nothing_else("7 turned back", &before.state, &hands);
    p.history("7 turned back");
    p.healthy("7 turned back", Some(0));
    p.dig("7 turned back", 1200);
    p.restored("7 turned back, from its store", "THERE_OLD", true, &hands);
    let before = p.seen_still();
    let ok = p.back();
    p.arrived("8 old again", &old, ok, &before, &hands);
    p.nothing_else("8 old again", &before.state, &hands);
    p.dig("8 old again", 1300);
    p.walk_and_talk("8 old again", 11, TALK);
    // Its archive cannot read the land edits between the turns: it waits, and the newer build catches up (10, 12).
    p.only_seen = true;
    p.history("8 old again");
    p.healthy("8 old again", None);
    p.only_seen = false;

    // The copy: the older build starts on it, by itself, with no store.
    let alone = p.base.join("alone");
    copy_all(&p.w.dir.join("before-blocks"), &alone);
    let socket = p.base.join("run/alone.sock");
    let mut child = Command::new(given("THERE_OLD"))
        .args(["serve", "--dir"])
        .arg(&alone)
        .arg("--socket")
        .arg(&socket)
        .args(["--machine", "other"])
        .env("BRAIN_MODE", "fake")
        .spawn()
        .unwrap();
    let mut s = connect_socket(&socket);
    let _ = s.flush();
    std::thread::sleep(Duration::from_secs(2));
    let runs = child.try_wait().unwrap().is_none();
    let _ = child.kill();
    let _ = child.wait();
    p.ask("9: the older build starts on the copy", runs, "");

    // Once more to the new build and into blocks, and the land stays.
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("10 new", &new, ok, &before, &hands);
    p.history("10 new");
    p.healthy("10 new", Some(0));
    let (ok, said) = p.tiles_command(&["--remove-copy"]);
    let gone = !p.w.dir.join("before-blocks").exists();
    p.ask("10 new: the copy goes when its operator says so", ok && gone, said);
    let ok = p.switched(|p| p.tiles_command(&["--into-blocks", "--window-s", "10"]).0);
    p.arrived("11 turned again", &new, ok, &before, &hands);
    p.nothing_else("11 turned again", &before.state, &hands);
    let (edits, no) = p.lay("11 turned again", if real { 60 } else { 8 });
    p.ask("11 turned again: the land", no.is_none(), no);
    let before = p.seen_still();
    let ok = p.switched(Place::restart);
    p.arrived("12 with the land, started again", &new, ok, &before, &hands);
    p.nothing_else("12 with the land, started again", &before.state, &hands);
    println!("SEEN 12: {edits} edits, ground {:?}", p.ground(&before.state));
    p.walk_and_talk("12", 11, TALK);
    p.history("12");
    p.healthy("12", Some(0));
    p.done();
}

/// As a world that has run for weeks: its log begins at a cut. Turned, started again, rebuilt from its store; then the
/// copy goes on in its place.
#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_world_whose_log_was_cut_is_turned() {
    let library = library("c");
    let mut p = Place::new("c", &library, &with_a_load(), 4, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    println!("SCENE c: ground {:?}", p.ground(&p.state()));
    p.has_a_creator();
    p.raw = "--compact-after 1 --checkpoint-every 20000".into();
    p.walk_and_talk("0 old, before the cut", 3, TALK);
    p.history("0 old, before the cut");
    let began = p.kept.borrow().len() as u64;
    let mut first = 0;
    for _ in 0..4 {
        p.switched(Place::restart);
        for n in 0..20 {
            let z = TALK[1] + if n % 2 == 0 { 4000 } else { 0 };
            p.walk(3, [TALK[0], z]);
            first = p.keep();
        }
        if first > began {
            break;
        }
    }
    p.raw.clear();
    p.switched(Place::restart);
    p.answers("0 old", &old);
    p.ask("0 old: its log was cut", first > began, (first, began));
    if first <= began {
        p.done();
        return;
    }
    p.dig("0 old", 700);
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("1 new", &new, ok, &before, &[]);
    p.restored("1 new, from its store", "THERE_OLD", true, &[]);
    let then = p.seen_still();
    let ok = p.switched(|p| p.tiles_command(&["--into-blocks", "--window-s", "10"]).0);
    p.arrived("2 turned", &new, ok, &then, &[]);
    p.nothing_else("2 turned", &then.state, &[]);
    p.dig("2 turned", 900);
    p.walk_and_talk("2 turned", 3, TALK);
    p.history("2 turned");
    p.healthy("2 turned", Some(0));
    let (_, no) = p.lay("2 turned", 8);
    p.ask("2 turned: more land", no.is_none(), no);
    p.restored("2 turned, from its store", "THERE_NEW", true, &[]);
    let before = p.seen_still();
    let ok = p.switched(Place::restart);
    p.arrived("3 started again", &new, ok, &before, &[]);
    p.nothing_else("3 started again", &before.state, &[]);
    p.history("3 started again");
    p.healthy("3 started again", Some(0));
    let before = p.seen_still();
    let ok = p.switched(|p| p.tiles_command(&["--into-one-piece", "--window-s", "10"]).0);
    p.arrived("4 turned back", &new, ok, &before, &[]);
    p.nothing_else("4 turned back", &before.state, &[]);
    p.dig("4 turned back", 1100);
    p.walk_and_talk("4 turned back", 3, TALK);
    p.history("4 turned back");
    p.healthy("4 turned back", Some(0));
    p.restored("4 turned back, from its store", "THERE_OLD", true, &[]);
    let before = p.seen_still();
    let ok = p.back();
    p.arrived("5 old again", &old, ok, &before, &[]);
    p.nothing_else("5 old again", &before.state, &[]);
    p.dig("5 old again", 1300);
    p.walk_and_talk("5 old again", 3, TALK);
    p.only_seen = true;
    p.history("5 old again");
    p.healthy("5 old again", None);
    p.only_seen = false;
    let stream = p.health_of("stream");
    p.ask("5 old again: its stream is there for viewers", stream.contains("serving"), stream);
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("6 new", &new, ok, &before, &[]);
    p.history("6 new");
    p.healthy("6 new", Some(0));
    let now = p.seen_still();
    p.the_copy_by_the_runbook("7 the copy", &then, &now, &[]);
    p.done();
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_small_world_is_turned() {
    turned("w");
}

#[test]
#[ignore = "needs two builds: v2/tools/ops/tests/there-and-back.sh"]
fn a_world_with_a_ground_of_8_mb_is_turned() {
    turned("r");
}

/// Trial, never merged: a turned world taken "forward" to the first build with blocks, which knows no turned one: by the
/// rollback, by `reads`, and by a plain `deploy`; and what that build makes of it, small and with a town's land.
fn round_about(tag: &str) {
    let library = library(tag);
    let mut things = chests_and_bowls();
    things.push(thing("crate_a", "crate", A));
    let mut p = Place::new(tag, &library, &things, 12, &[]);
    let (old, new) = (p.old.clone(), p.new.clone());
    p.has_a_creator();
    p.switched(Place::restart);
    p.answers("0 old", &old);
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("1 new", &new, ok, &before, &[]);
    let before = p.seen_still();
    let ok = p.switched(|p| p.tiles_command(&["--into-blocks", "--window-s", "10"]).0);
    p.arrived("2 turned", &new, ok, &before, &[]);
    let (edits, no) = p.lay("2 turned", if tag.starts_with('r') { 60 } else { 8 });
    p.ask("2 turned: the land", no.is_none(), (edits, no));
    println!("SEEN 2 turned: ground {:?}", p.ground(&p.state()));
    let went = p.rolled_back(&[]);
    p.ask("3: a rollback is refused", !went, went);
    let (name, deploy) = (p.name.clone(), given("THERE_BIN").join("deploy"));
    let (reads, said) = p.run(&deploy, &["reads", &name, &old, "--wrote", &new]);
    p.ask("3: `reads` refuses it", !reads && said.contains("kept-unread"), said);
    // The folder without its step, as a store gives it back, before a start of the new build has said it.
    let step = p.w.dir.join("tiles.step");
    let had = std::fs::read(&step).unwrap();
    std::fs::remove_file(&step).unwrap();
    let (reads, said) = p.run(&deploy, &["reads", &name, &old, "--wrote", &new]);
    println!("SEEN 3: without its step `reads` says {reads}: {said}");
    std::fs::write(&step, had).unwrap();
    let before = p.seen_still();
    let mut said = String::new();
    let went = p.switched(|p| {
        let (ok, all) = p.deployed("THERE_OLD", &p.old, &[]);
        said = all;
        ok
    });
    println!("SEEN 4: a plain deploy to the older build: {went}: {}", said.lines().rev().take(6).collect::<Vec<_>>().join(" / "));
    if !went {
        p.answers("4", &new);
        p.done();
        return;
    }
    p.arrived("4 on the older build", &old, went, &before, &[]);
    p.nothing_else("4 on the older build", &before.state, &[]);
    println!("SEEN 4: ground {:?}, its process at most {}", p.ground(&p.state()), p.peak());
    p.dig("4 on the older build", 1100);
    p.walk_and_talk("4 on the older build", 11, TALK);
    println!("SEEN 4: checkpoints {}, archive {}, stream {}, said {}", p.health_of("checkpoint"), p.health_of("archive"), p.health_of("stream"), {
        let log = std::fs::read_to_string(p.base.join("unit/log")).unwrap_or_default();
        log.lines().filter(|l| l.contains("refus") || l.contains("fail") || l.contains("large")).rev().take(8).collect::<Vec<_>>().join(" / ")
    });
    let before = p.seen_still();
    let ok = p.switched(Place::restart);
    p.arrived("5 there, started again", &old, ok, &before, &[]);
    p.nothing_else("5 there, started again", &before.state, &[]);
    let before = p.seen_still();
    let ok = p.forward();
    p.arrived("6 new again", &new, ok, &before, &[]);
    p.nothing_else("6 new again", &before.state, &[]);
    p.dig("6 new again", 1300);
    println!("SEEN 6: {}; archive {}, stream {}", p.tiles_command(&[]).1, p.health_of("archive"), p.health_of("stream"));
    let went = p.rolled_back(&[]);
    p.ask("6: a rollback is refused again", !went, went);
    p.done();
}

#[test]
#[ignore = "needs two builds"]
fn rdt_round_small() {
    round_about("w");
}

#[test]
#[ignore = "needs two builds"]
fn rdt_round_large() {
    round_about("r");
}
