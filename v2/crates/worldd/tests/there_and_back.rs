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
case $1 in
  restart)
    stop
    n=${*: -1}; n=${n#worldd@}; n=${n%.service}
    echo "unit: start" >> "$dir/log"
    WORLDD_SOCKET=$WORLDS_ROOT/../run/$n.sock setsid "$THERE_BIN/supervisor" launch "$n" >> "$dir/log" 2>&1 < /dev/null &
    echo $! > "$dir/pid" ;;
  stop) stop ;;
  show)
    case "$*" in
      *NRestarts*) if runs; then echo 0; else echo 1; fi ;;
      *) echo ActiveState=active; echo ExecMainStatus=0 ;;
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
    no: Vec<String>,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = self.systemctl(&["stop"]).status();
    }
}

impl Place {
    /// The world seeded by the old build from `library` (a folder of entries), `short` Souls 700 mm high.
    fn new(tag: &str, library: &Path, things: &[Thing], souls: u64, short: &[usize]) -> Place {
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
        let ctl = base.join("bin/systemctl");
        std::fs::write(&ctl, SYSTEMCTL).unwrap();
        let mode = <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
        std::fs::set_permissions(&ctl, mode).unwrap();
        let [old, new] = ["THERE_OLD", "THERE_NEW"].map(|k| {
            let bytes = std::fs::read(given(k)).unwrap();
            let hash = supervisor::build_hash(&bytes);
            let at = supervisor::build_path(&base.join("m"), &hash);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::copy(given(k), &at).unwrap();
            to_hex(&hash)
        });
        let text = facts(things, library);
        let path = base.join("facts.json");
        std::fs::write(&path, &text).unwrap();
        let im = import_eden::load(&text).expect("the facts load");
        let seeded = base.join("seeded");
        let out = Command::new(given("THERE_OLD"))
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
            no: Vec::new(),
        };
        let old = p.old.clone();
        p.pin(&old);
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
            said.lines().partition(|l| l.contains("entries"));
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
        let old: Vec<(u64, Option<Id>)> =
            self.hands.drain(..).map(|h| (h.sequence, h.crew)).collect();
        let ok = switch(self);
        self.hands = self.connect(old.iter().map(|o| o.0).collect());
        for (h, (_, crew)) in self.hands.iter_mut().zip(old) {
            h.crew = crew;
        }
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
    }

    /// Forward to the new build, as a release moves a world: its entries staged, then `deploy`.
    fn forward(&mut self) -> bool {
        self.switched(|p| {
            let (dir, kinds) = (p.w.dir.display().to_string(), given("THERE_NEW_KINDS"));
            let stage = [
                "entries",
                "stage",
                "--dir",
                &dir,
                "--kinds",
                kinds.to_str().unwrap(),
            ];
            let (staged, _) = p.run(&given("THERE_NEW"), &stage);
            let deploy = given("THERE_BIN").join("deploy");
            let (ok, _) = p.run(&deploy, &[&p.name, &p.new, "--window-s", "10"]);
            staged && ok
        })
    }

    fn back(&mut self) -> bool {
        self.switched(|p| {
            let kinds = given("THERE_OLD_KINDS");
            let deploy = given("THERE_BIN").join("deploy");
            let kinds = kinds.to_str().unwrap();
            let args = [
                "rollback", &p.name, &p.old, "--from", &p.new, "--kinds", kinds,
            ];
            p.run(&deploy, &args).0
        })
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
        self.copy(&logged(&self.w)).tree().to_state()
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
        last_row(&self.w, self.body(soul)?)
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
        let crew = created_by(&self.w, &got.entries, "mars:carry_activity@");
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
            records: logged(&self.w).len(),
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
            .filter(|(_, (b, a))| b != a)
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
    }

    /// Whether the store's archive holds the world as it is now, and as it was at every moment asked before.
    fn history(&mut self, stage: &str) {
        let parts = logged(&self.w);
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
            prefix: format!("h/{}/{}/", self.name, to_hex(&self.w.root.scope().0)),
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
