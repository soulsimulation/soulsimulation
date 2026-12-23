
// ---- #9806, a trial only ----

static BIN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
fn worldd_bin() -> PathBuf {
    let b = BIN.lock().unwrap().clone();
    b.unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_worldd")))
}
fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| panic!("{name}")))
}
/// The release a step runs: 0.197's program, or this branch's.
fn run_as(old: bool) {
    *BIN.lock().unwrap() = old.then(|| env_path("OLD_WORLDD"));
}

const TEN: [(&str, i64, i64); 10] = [
    ("eden:altar", 1500, 1000),
    ("eden:bread_board", 1060, 980),
    ("eden:cold_meal_bench", 1080, 980),
    ("eden:crate", 570, 510),
    ("eden:desk", 960, 760),
    ("eden:field_writing_desk", 1070, 1000),
    ("eden:lantern_oil_station", 1250, 980),
    ("eden:leatherworking_bench", 1050, 920),
    ("eden:sink", 1084, 895),
    ("eden:wood_carving_bench", 1120, 980),
];

fn said(what: &str, out: std::process::Output) -> i32 {
    for l in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
        if TEN.iter().any(|t| l.contains(t.0)) || l.contains("refused") || l.contains("not put back") || l.contains("toolbox") {
            println!("{what}: {l}");
        }
    }
    println!("{what}: exit {:?}", out.status.code());
    out.status.code().unwrap_or(-1)
}

/// The world's entries brought to `kinds` by this branch's own step, and put in place as a deploy does.
fn forward(dir: &Path, kinds: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["entries", "stage", "--dir"]).arg(dir).arg("--kinds").arg(kinds).output().unwrap();
    assert_eq!(said("stage", out), 0);
    std::fs::rename(dir.join("entries"), dir.join("entries.before")).unwrap();
    std::fs::rename(dir.join("entries.next"), dir.join("entries")).unwrap();
}

/// Each node's boxes the log sets from part `from` on: `(node, rows)`; at its create, or by a set.
fn boxes_set(dir: &Path, from: usize) -> Vec<(Id, Value, bool)> {
    let mut out = Vec::new();
    for p in body_steps::parts(dir).iter().skip(from) {
        for e in &p.effects {
            let replica::effects::Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                match &c.change {
                    replica::effects::Change::Create { node, fields, .. } => {
                        if let Some(v) = fields.get(&import_eden::F_SOLIDS) {
                            out.push((*node, v.clone(), true));
                        }
                    }
                    replica::effects::Change::Set { node, field, to, .. } if *field == import_eden::F_SOLIDS => {
                        out.push((*node, to.clone(), false));
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// Where the log has `node` last: its parent and its place there.
fn last_place(dir: &Path, node: Id) -> (Id, Vec3) {
    let mut at = None;
    for p in body_steps::parts(dir) {
        for e in p.effects {
            match e.body {
                replica::effects::Body::Changes(cs) => {
                    for c in cs {
                        match c.change {
                            replica::effects::Change::Create { node: n, pose, .. }
                            | replica::effects::Change::Reparent { node: n, pose, .. } if n == node => {
                                at = Some((pose.frame.node, pose.position));
                            }
                            _ => {}
                        }
                    }
                }
                replica::effects::Body::Transfer(replica::effects::TransferRec::Leave { node: n, pose, .. }) if n == node => {
                    at = Some((pose.frame.node, pose.position));
                }
                _ => {}
            }
        }
    }
    at.expect("in the log")
}

fn parts_n(dir: &Path) -> usize {
    if dir.join("log").exists() { body_steps::parts(dir).len() } else { 0 }
}

struct Desk { kind: &'static str, id: Id, at: (i64, i64), old: bool }

struct Tops { w: Seeded, socket: PathBuf, tree: replica::tree::Tree, kinds: Vec<String>, version: u64, edits: u64, acts: u64, bad: Vec<String> }

impl Tops {
    fn kind(&self, plain: &str) -> Name {
        self.kinds.iter().find(|k| replica::world_model::plain(k) == plain).map(|k| Name::new(k).unwrap()).unwrap_or_else(|| panic!("{plain}: {:?}", self.kinds))
    }
    /// A creator's place of `kind` on the open ground at (x, z) m and `y` mm.
    async fn place(&mut self, ws: &mut Ws, creator: Actor, kind: &str, on: Id, at: Vec3) -> Got {
        let op = Op::Place {
            name: 1, kind: self.kind(kind), parent: Ref::Node(on),
            at: Spot { slot: None, position: at, orientation: Quat::IDENTITY,
                support: Support::Surface { surface: on, height: at.y } },
            audience: Audience::Everyone, fields: BTreeMap::new(),
        };
        self.edits += 1;
        let (got, _) = send(ws, edit_intent(&self.w, creator, self.edits, self.version, op)).await;
        self.version = self.version.max(got.version);
        got
    }
    fn act(&mut self, s: &mut UnixStream, verb: &str, target: Id, parameters: BTreeMap<u64, Value>) -> Got {
        self.acts += 1;
        let i = Intent {
            actor: Actor::Soul(self.w.souls[0]), verb: Name::new(verb).unwrap(), target: Some(Target::Node(target)), parameters,
            sequence: self.acts, basis: basis(self.w.root.scope(), 0), expiry: answers::now() + 120_000_000,
            resources: Vec::new(), fallbacks: Vec::new(), replaces: None, body: None, reflex: false,
        };
        let bytes = encode(&i.to_value()).unwrap();
        s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes()).unwrap();
        s.write_all(&bytes).unwrap();
        let got = socket_end(s);
        self.version = self.version.max(got.version);
        got
    }
    fn to(&mut self, s: &mut UnixStream, x: i64, z: i64) -> Got {
        let g = self.w.ground;
        self.act(s, "eden:walk", g, BTreeMap::from([(1, Value::Array(vec![int(x), int(0), int(z)]))]))
    }
    fn bad(&mut self, why: String) { println!("  BAD {why}"); self.bad.push(why); }

    /// `thing` set on `d` by the Soul, and taken back: how high it stood over the ground, mm.
    fn on(&mut self, s: &mut UnixStream, (what, thing): (&str, Id), d: &Desk, when: &str, want: i64) {
        let got = self.act(s, "eden:walk", d.id, BTreeMap::new());
        if got.kind != 1 { return self.bad(format!("{when} {}: the walk to it: {got:?}", d.kind)); }
        let on = BTreeMap::from([(1, Value::Text(Name::new("place:on").unwrap())), (2, d.id.to_value())]);
        let got = self.act(s, "hands:set-down", thing, on);
        if got.kind != 1 { return self.bad(format!("{when} {} {}: {what} set down: {got:?}", d.old, d.kind)); }
        let (parent, at) = last_place(&self.w.dir, thing);
        let y = at.y / 1000;
        println!("  {when}: {what} on the {} {}: {y} mm (want {want}); on it: {}; at {} {}", if d.old { "old" } else { "new" }, d.kind, parent == d.id, at.x / 1000, at.z / 1000);
        if y != want || parent != d.id { self.bad(format!("{when} {} {}: {what} at {y}, not {want}", d.old, d.kind)); }
        let got = self.act(s, "eden:take", thing, BTreeMap::new());
        if got.kind != 1 { self.bad(format!("{when} {}: {what} taken back: {got:?}", d.kind)); }
    }

    /// The way from one side of `d` to the other, relative to it: each row the world wrote of the body, mm.
    fn round(&mut self, s: &mut UnixStream, d: &Desk) -> Vec<[i64; 2]> {
        let (x, z) = (d.at.0 * M, d.at.1 * M);
        let me = births(&self.w)[0].0;
        self.to(s, x - 1_700_000, z + 100_000);
        let n = body_steps::rows(&self.w.dir, &self.tree, &[], me).len();
        let got = self.to(s, x + 1_700_000, z + 100_000);
        if got.kind != 1 { self.bad(format!("{}: the way across: {got:?}", d.kind)); }
        body_steps::rows(&self.w.dir, &self.tree, &[], me)[n..].iter().map(|r| [(r.at.x - x) / 1000, (r.at.z - z) / 1000]).collect()
    }
}

fn wide(t: &[[i64; 2]]) -> (i64, i64, i64) {
    let len = t.windows(2).map(|p| (((p[1][0] - p[0][0]).pow(2) + (p[1][1] - p[0][1]).pow(2)) as f64).sqrt()).sum::<f64>() as i64;
    (len, t.iter().map(|p| p[1]).min().unwrap_or(0), t.iter().map(|p| p[1]).max().unwrap_or(0))
}
/// How far trace `a` strays from the line of trace `b`, mm.
fn off(a: &[[i64; 2]], b: &[[i64; 2]]) -> i64 {
    let to = |p: &[i64; 2]| b.windows(2).map(|s| {
        let (d, q) = ([(s[1][0] - s[0][0]) as f64, (s[1][1] - s[0][1]) as f64], [(p[0] - s[0][0]) as f64, (p[1] - s[0][1]) as f64]);
        let l = d[0] * d[0] + d[1] * d[1];
        let u = if l == 0.0 { 0.0 } else { ((q[0] * d[0] + q[1] * d[1]) / l).clamp(0.0, 1.0) };
        ((q[0] - u * d[0]).powi(2) + (q[1] - u * d[1]).powi(2)).sqrt()
    }).fold(f64::MAX, f64::min);
    a.iter().map(to).fold(0.0, f64::max) as i64
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a trial: OLD_WORLDD, OLD_KINDS"]
async fn tops_a_cup_on_old_and_new_across_a_switch_and_back() {
    let d = scratch("tops");
    let entries = env_path("OLD_KINDS");
    let new_kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else { panic!("facts") };
    let mut all: Vec<&str> = TEN.iter().map(|t| t.0).collect();
    all.extend(["eden:cup", "eden:oil_lantern", "eden:desk_lamp"]);
    for (k, v) in top.iter_mut() {
        if let ("kinds", json::Value::Arr(a)) = (k.as_str(), v) {
            for k in &all {
                let n = k.trim_start_matches("eden:");
                let hash = replica::encode::to_hex(&replica::ids::sha256(format!("tops/{n}").as_bytes()));
                a.push(json::parse(&format!(r#"{{"ref":"core-{n}@1","hash":"{hash}","name":"core:{n}","form":"point"}}"#)).unwrap());
            }
        }
    }
    let text = f.to_json();
    run_as(true);
    let w = seed_entries(&d, &text, 1, (0, 0), Some(&entries));
    let tree = import_eden::load(&text).unwrap().tree;
    let (id, creator) = creator(0xc9);
    static_creator(&w, id);
    let socket = d.join("s");
    let mut t = Tops { w, socket, tree, kinds: Vec::new(), version: 0, edits: 0, acts: 0, bad: Vec::new() };
    let mut desks: Vec<Desk> = Vec::new();
    let mut ways: BTreeMap<&str, Vec<[i64; 2]>> = BTreeMap::new();
    let mut held: Vec<(&str, Id)> = Vec::new();
    for (step, old) in [("0.197", true), ("the change", false), ("0.197 again", true)] {
        println!("== {step}");
        let before = parts_n(&t.w.dir);
        if step == "the change" { forward(&t.w.dir, &new_kinds); }
        if step == "0.197 again" {
            let scratch = d.join("back");
            std::fs::create_dir_all(&scratch).unwrap();
            let out = Command::new(env!("CARGO_BIN_EXE_worldd")).args(["entries", "back", "--dir"]).arg(&t.w.dir)
                .arg("--old").arg(env_path("OLD_WORLDD")).arg("--scratch").arg(&scratch).arg("--kinds").arg(env_path("OLD_KINDS")).output().unwrap();
            said("back", out);
            let back = t.w.dir.join("entries.back");
            println!("entries.back staged: {}", back.is_dir());
            if back.is_dir() {
                std::fs::rename(t.w.dir.join("entries"), t.w.dir.join("entries.left")).unwrap();
                std::fs::rename(&back, t.w.dir.join("entries")).unwrap();
            }
        }
        run_as(old);
        let s = serve_with(&t.w, &t.socket.clone(), None);
        s.line("listening ", 120);
        std::thread::sleep(Duration::from_secs(2));
        let wrote = boxes_set(&t.w.dir, before);
        println!("boxes the start wrote: {}", wrote.len());
        if step != "0.197" && !wrote.is_empty() { t.bad(format!("{step}: the start wrote {wrote:?}")); }
        let text = std::fs::read_to_string(t.w.dir.join("world.kinds")).unwrap();
        t.kinds = text.lines().filter(|l| !l.trim_start().starts_with('#'))
            .flat_map(|l| replica::world_model::parse_kinds(l).unwrap().into_keys()).collect();
        let mut soul = connect_socket(&t.socket);
        soul.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
        let (url, tokens) = gateway(&t.socket.clone(), &[creator]).await;
        let mut ws = sign_in(&url, &tokens[0]).await;
        let got = t.to(&mut soul, 0, 3 * M);
        assert_eq!(got.kind, 1, "{got:?}");
        if held.is_empty() {
            for (n, kind) in ["eden:cup", "eden:oil_lantern"].into_iter().enumerate() {
                let got = t.place(&mut ws, creator, kind, t.w.ground, Vec3::new(n as i64 * M, 0, 4 * M)).await;
                assert_eq!(got.kind, 1, "{kind}: {got:?}");
                let c = got.names[&1];
                held.push((&kind[5..], c));
                let got = t.act(&mut soul, "eden:walk", c, BTreeMap::new());
                assert_eq!(got.kind, 1, "{got:?}");
                let got = t.act(&mut soul, "eden:take", c, BTreeMap::new());
                assert_eq!(got.kind, 1, "{got:?}");
            }
        }
        if step != "0.197 again" {
            for (k, &(kind, _, _)) in TEN.iter().enumerate() {
                let at = (k as i64 * 5 - 22, if old { -20 } else { -10 });
                let got = t.place(&mut ws, creator, kind, t.w.ground, Vec3::new(at.0 * M, 0, at.1 * M)).await;
                assert_eq!(got.kind, 1, "{kind}: {got:?}");
                desks.push(Desk { kind, id: got.names[&1], at, old });
            }
            for (n, v, made) in boxes_set(&t.w.dir, before) {
                if let Some(d) = desks.iter().find(|d| d.id == n && d.old == old) {
                    println!("  {} stored {v:?} at its place: {made}", d.kind);
                }
            }
        }
        for d in std::mem::take(&mut desks) {
            let (_, was, now) = *TEN.iter().find(|x| x.0 == d.kind).unwrap();
            let want = if d.old { was } else { now };
            // What is on a shut crate is hidden with what is in it, in 0.197 too: it is opened for the while.
            let shut = d.kind == "eden:crate";
            if shut {
                t.act(&mut soul, "eden:walk", d.id, BTreeMap::new());
                let got = t.act(&mut soul, "eden:open", d.id, BTreeMap::new());
                if got.kind != 1 { t.bad(format!("{step} the crate opened: {got:?}")); }
            }
            for thing in &held { t.on(&mut soul, *thing, &d, step, want); }
            if shut {
                let got = t.act(&mut soul, "eden:close", d.id, BTreeMap::new());
                if got.kind != 1 { t.bad(format!("{step} the crate shut: {got:?}")); }
            }
            // A creator's lamp, 510 mm high, on its top.
            let got = t.place(&mut ws, creator, "eden:desk_lamp", d.id, Vec3::new(0, want * 1000, 0)).await;
            println!("  {step}: a creator's lamp on it at {want} mm: {} {}", got.kind, got.reason);
            if got.kind != 1 { t.bad(format!("{step} {} {}: a creator's lamp: {got:?}", d.old, d.kind)); } else {
                t.edits += 1;
                let remove = edit_intent(&t.w, creator, t.edits, t.version, Op::Remove { node: Ref::Node(got.names[&1]) });
                let (gone, _) = send(&mut ws, remove).await;
                t.version = t.version.max(gone.version);
                if gone.kind != 1 { t.bad(format!("the lamp taken away: {gone:?}")); }
            }
            let way = t.round(&mut soul, &d);
            let first = ways.entry(d.kind).or_insert_with(|| way.clone()).clone();
            let far = off(&way, &first).max(off(&first, &way));
            println!("  {step}: the way across {} {}: {} rows, (length, least z, most z) {:?}, {far} mm off the first", if d.old { "old" } else { "new" }, d.kind, way.len(), wide(&way));
            if way.len() < 10 { t.bad(format!("{step} {}: only {} rows of the way", d.kind, way.len())); }
            if far > 30 { t.bad(format!("{step} {} {}: the way is {far} mm off", d.old, d.kind)); }
            desks.push(d);
        }
        drop(ws);
        drop(soul);
        drop(s);
    }
    assert!(t.bad.is_empty(), "{:#?}", t.bad);
}

#[test]
#[ignore = "a trial: OLD_WORLDD, OLD_KINDS, WORLDS, BARE_KINDS"]
fn tops_the_first_start_writes_no_boxes_to_what_stands() {
    let new_kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut bad = Vec::new();
    for facts in std::env::var("WORLDS").unwrap().split(',') {
        let text = std::fs::read_to_string(facts).unwrap();
        for (what, kinds, some) in [("the change", new_kinds.clone(), false), ("the change and a toolbox with boxes", env_path("BARE_KINDS"), true)] {
            let name = Path::new(facts).file_name().unwrap().to_str().unwrap().to_owned();
            let d = scratch(&format!("st-{}", &name[..4]));
            run_as(true);
            let old = env_path("OLD_KINDS");
            let w = seed_entries(&d, &text, 1, (0, 0), Some(&old));
            let socket = d.join("s");
            for back in [false, true] {
                if back { forward(&w.dir, &kinds); }
                run_as(!back);
                let before = parts_n(&w.dir);
                let s = serve_with(&w, &socket, None);
                s.line("listening ", 600);
                std::thread::sleep(Duration::from_secs(5));
                drop(s);
                let wrote = boxes_set(&w.dir, before);
                println!("{name}: {} start: {} boxes written {:?}", if back { what } else { "0.197's own first" }, wrote.len(), wrote.iter().take(4).collect::<Vec<_>>());
                if back && wrote.is_empty() == (some && name.starts_with("eden")) { bad.push(format!("{name}: {what}: {}", wrote.len())); }
            }
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
