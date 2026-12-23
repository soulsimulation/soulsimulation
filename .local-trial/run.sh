set -uo pipefail
which=rooms
first=1b606bb10d5610af13a593daac39b2488dcbf5c9
last=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
here=$PWD
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 60 origin "$GITHUB_REF"
export CARGO_TARGET_DIR=$here/v2/target
bin=$RUNNER_TEMP/bin; mkdir -p $bin
at=$here
if [ $which = last ]; then git fetch -q --depth 1 origin $last; git worktree add -q --detach $RUNNER_TEMP/last $last; at=$RUNNER_TEMP/last; fi
if [ $which = first ]; then git show $first:v2/crates/worldd/src/views/subscription.rs > v2/crates/worldd/src/views/subscription.rs; fi
(cd $at/v2 && cargo build -p worldd -p gatewayd --bins --locked 2>&1 | grep -vE "$q" | tail -20; exit ${PIPESTATUS[0]}) || { echo "no programs"; exit 1; }
cp $CARGO_TARGET_DIR/debug/worldd $CARGO_TARGET_DIR/debug/gatewayd $bin/
cat >> v2/crates/worldd/tests/words_over_restart.rs <<'T'

/// Trial only (#9515): whole programs, an owner's page that follows its ten Souls, and one ordinary listener.
mod whole {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use gatewayd::token::ViewKey;
    use gatewayd::views::{ITEM, SUBSCRIBE};
    use replica::intents::{Hello, PROTOCOL};
    use replica::speech::heard;
    use tokio_tungstenite::tungstenite::Message;

    type Ws = tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >;
    /// When, how many bytes, which kind of item, and which line if it is one.
    type Seen = Arc<Mutex<Vec<(f64, usize, u64, Option<usize>)>>>;

    const ON: f64 = 10.0;
    const OFF: f64 = 70.0;
    const END: f64 = 85.0;

    async fn next(ws: &mut Ws) -> Option<Value> {
        loop {
            match ws.next().await? {
                Ok(Message::Binary(b)) => return Some(decode(&b).unwrap().value),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }
    async fn put(ws: &mut Ws, v: &Value) {
        let _ = ws.send(Message::Binary(encode(v).unwrap().into())).await;
    }
    async fn signed_in(url: &str, token: &str) -> Ws {
        let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let hello = Hello {
            protocol: PROTOCOL,
            build: Vec::new(),
            refused: None,
            other: None,
        };
        ws.send(Message::Binary(hello.to_bytes().unwrap().into())).await.unwrap();
        next(&mut ws).await.expect("a hello");
        put(&mut ws, &Value::Map([(1, Value::Text(Name::new(token).unwrap()))].into())).await;
        let v = next(&mut ws).await.expect("an outcome");
        assert!(matches!(&v, Value::Map(m) if m.contains_key(&4)), "signed in");
        ws
    }
    fn follow(bodies: &[Id], level: u64, budget: u64) -> Value {
        let each = bodies.iter().map(|b| Value::Map([(2, b.to_value())].into()));
        let request = [
            (1, Value::Array(each.collect())),
            (2, Value::Uint(level)),
            (3, Value::Uint(budget)),
        ];
        Value::Map([(SUBSCRIBE, Value::Map(request.into()))].into())
    }
    /// Reads what comes until `until`; whether the socket still stands then.
    async fn read(ws: &mut Ws, zero: Instant, until: f64, seen: &Seen) -> bool {
        loop {
            let left = (until - zero.elapsed().as_secs_f64()).max(0.0);
            match tokio::time::timeout(Duration::from_secs_f64(left), next(ws)).await {
                Err(_) => return true,
                Ok(None) => return false,
                Ok(Some(Value::Map(m))) => {
                    let Some(Value::Bytes(i)) = m.get(&ITEM) else {
                        continue;
                    };
                    let kind = match decode(i).unwrap().value {
                        Value::Map(m) => match m.get(&1) {
                            Some(Value::Uint(k)) => *k,
                            _ => 0,
                        },
                        _ => 0,
                    };
                    let line = heard(i).unwrap().map(|h| {
                        let words = String::from_utf8(h.words.unwrap_or_default()).unwrap();
                        let n: String = words.chars().filter(char::is_ascii_digit).collect();
                        n.parse().unwrap_or(usize::MAX)
                    });
                    let at = zero.elapsed().as_secs_f64();
                    seen.lock().unwrap().push((at, i.len(), kind, line));
                }
                Ok(Some(_)) => {}
            }
        }
    }

    fn program(path: &str, args: &[&std::ffi::OsStr], log: &Path) -> Served {
        let out = std::fs::File::create(log).unwrap();
        let mut c = Command::new(path);
        for k in ["WORLDD_STORE", "DIRECTORY_STORE_URL", "SOULS_BACKUP_URL", "SOULS_BACKUP_KEY_FILE"] {
            c.env_remove(k);
        }
        let mut child = c
            .args(args)
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("it starts");
        let from = Instant::now();
        loop {
            let said = std::fs::read_to_string(log).unwrap_or_default();
            if said.contains("listening ") {
                return Served { child };
            }
            let ended = child.try_wait().unwrap();
            assert!(ended.is_none() && from.elapsed() < Duration::from_secs(180), "{said}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn memory_kb(pid: u32) -> u64 {
        let text = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        let line = text.lines().find(|l| l.starts_with("VmRSS:")).unwrap_or("");
        line.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(0)
    }

    #[test]
    #[ignore = "driven by the harness"]
    fn whole_page() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k}"));
        let (worldd, gatewayd, mode) = (var("WORLDD"), var("GATEWAYD"), var("MODE"));
        let d = PathBuf::from(var("WHOLE_ROOT"));
        std::fs::create_dir_all(&d).unwrap();
        let facts = testworld::generate(1, 0).expect("the test world").text;
        std::fs::write(d.join("facts.json"), &facts).unwrap();
        let (dir, sock) = (d.join("w"), d.join("s"));
        let doors = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/doors");
        let out = Command::new(&worldd)
            .args(["seed", "--facts"])
            .arg(d.join("facts.json"))
            .arg("--dir")
            .arg(&dir)
            .arg("--entries")
            .arg(&doors)
            .args(["--souls", "12", "--at", "-50,30"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
        let scope = from_hex(meta.get("souls_scope").and_then(Json::str).unwrap()).unwrap();
        let scope = Scope(scope.try_into().unwrap());
        let souls: Vec<Id> = (1..=12).map(|c| Id::new(scope, c).unwrap()).collect();
        let im = import_eden::load(&facts).unwrap();
        let world = program(
            &worldd,
            &["serve", "--dir", dir.to_str().unwrap(), "--socket", sock.to_str().unwrap(), "--checkpoint-every", "8388608"]
                .map(std::ffi::OsStr::new),
            &d.join("world.log"),
        );
        let key = [0x5a; 32];
        std::fs::write(d.join("key"), to_hex(&key)).unwrap();
        let free = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let listen = free.local_addr().unwrap().to_string();
        drop(free);
        let build = format!("1220{}", "ab".repeat(32));
        let (tokens, entries, key_file) = (dir.join("tokens"), dir.join("entries"), d.join("key"));
        let gate = program(
            &gatewayd,
            &["--listen", &listen, "--world", sock.to_str().unwrap(), "--tokens", tokens.to_str().unwrap(), "--build", &build,
              "--entries", entries.to_str().unwrap(), "--view-key", key_file.to_str().unwrap()]
                .map(std::ffi::OsStr::new),
            &d.join("gate.log"),
        );
        let url = format!("ws://{listen}{}", gatewayd::socket::PATH);
        // Where each stands: who speaks, who listens, then the owner's ten, two in a place.
        let goals: [(&str, [i64; 3]); 12] = [
            ("ground", [-40_000, 0, 30_000]),
            ("ground", [-40_000, 0, 31_500]),
            ("ground", [-38_500, 0, 30_000]),
            ("ground", [-41_500, 0, 30_000]),
            ("hall/floor-0", [-2_000, 0, -15_000]),
            ("hall/floor-0", [2_000, 0, -15_000]),
            ("building/floor-0", [-5_000, 0, -4_000]),
            ("building/floor-0", [-5_000, 0, 4_000]),
            ("building/floor-1", [-5_000, 3_000, -4_000]),
            ("building/floor-1", [-5_000, 3_000, 4_000]),
            ("building/floor-2", [0, 6_000, 0]),
            ("building/floor-2", [2_000, 6_000, 0]),
        ];
        let go = |k: usize| {
            let mut s = Speaker {
                soul: souls[k],
                lineage: im.nodes["world"].scope(),
                socket: sock.clone(),
                link: None,
                sequence: 0,
            };
            let (name, at) = goals[k];
            let node = im.nodes[name];
            std::thread::spawn(move || {
                let int = |v: i64| {
                    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
                };
                let to = Value::Array(at.map(|v| int(v * 1000)).to_vec());
                s.act("eden:walk", Some(node), BTreeMap::from([(1, to)]));
                s
            })
        };
        let far: Vec<_> = (4..12).map(go).collect();
        let there: Vec<bool> = far.into_iter().map(|t| t.join().is_ok()).collect();
        println!("walked to their places: {there:?}");
        let mut speaker = go(0).join().expect("the speaker is there");
        for k in 1..4 {
            go(k).join().expect("on the ground");
        }
        std::thread::sleep(Duration::from_secs(5));
        let bodies: Vec<Id> = souls.iter().map(|s| body_of(&dir, *s)).collect();
        let secrets = std::fs::read_to_string(dir.join("souls.tokens")).unwrap();
        let mine = secrets.lines().nth(1).unwrap().to_owned();
        let grants: Vec<String> =
            souls[2..].iter().map(|s| Grant::Actor(Actor::Soul(*s)).to_text()).collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let body = format!("view.{}.{}", now + 600, grants.join("/"));
        let token = format!("{body}.{}", to_hex(&ViewKey::new(key).mac(body.as_bytes())));

        let threads = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let (page_saw, listener_saw): (Seen, Seen) = Default::default();
        let zero = Instant::now();
        let clock = move || zero.elapsed().as_secs_f64();
        let hears = threads.spawn({
            let (url, seen, me) = (url.clone(), listener_saw.clone(), bodies[1]);
            async move {
                let mut opened = 0;
                while clock() < END {
                    let mut ws = signed_in(&url, &mine).await;
                    opened += 1;
                    put(&mut ws, &follow(&[me], 2, 8_000)).await;
                    read(&mut ws, zero, END, &seen).await;
                }
                opened
            }
        });
        let page = threads.spawn({
            let (url, seen, own, again) = (url.clone(), page_saw.clone(), bodies[2..].to_vec(), mode == "again");
            async move {
                tokio::time::sleep(Duration::from_secs_f64(ON - clock())).await;
                let mut opened = Vec::new();
                while clock() < OFF - 1.0 {
                    let mut ws = signed_in(&url, &token).await;
                    opened.push(clock());
                    // `followFrame`'s own: counts, 8,000 bytes a second.
                    put(&mut ws, &follow(&own, 4, 8_000)).await;
                    let until = if again { (clock() + 9.0).min(OFF) } else { OFF };
                    if read(&mut ws, zero, until, &seen).await {
                        let _ = ws.close(None).await;
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                opened
            }
        });
        let (mut said, mut memory) = (Vec::new(), Vec::new());
        for n in 0.. {
            let due = n as f64 * 0.5;
            if due >= END - 2.0 {
                break;
            }
            std::thread::sleep(Duration::from_secs_f64((due - clock()).max(0.0)));
            let own = n % 2 == 1;
            said.push((n, clock(), own));
            speaker.say(Some(bodies[if own { 2 } else { 1 }]), &format!("line {n}."));
            if n % 20 == 0 {
                memory.push(memory_kb(world.child.id()) / 1024);
            }
        }
        let (opened, listened) = threads.block_on(async { (page.await.unwrap(), hears.await.unwrap()) });
        let (page_saw, listener_saw) = (page_saw.lock().unwrap(), listener_saw.lock().unwrap());
        let a_second = |f: &dyn Fn(&(f64, usize, u64, Option<usize>)) -> usize| -> Vec<usize> {
            let of = |s: usize| page_saw.iter().filter(|x| x.0 as usize == s).map(f).sum();
            (ON as usize..OFF as usize).map(of).collect()
        };
        let came = |own: bool, saw: &[(f64, usize, u64, Option<usize>)]| -> Vec<String> {
            said.iter()
                .filter(|s| s.2 == own && (!own || (ON + 1.0..OFF - 1.0).contains(&s.1)))
                .map(|s| {
                    let at = saw.iter().find(|x| x.3 == Some(s.0)).map(|x| x.0);
                    at.map_or("-".into(), |t| format!("{:.1}", t - s.1))
                })
                .collect()
        };
        let kinds = |k: u64| page_saw.iter().filter(|x| x.2 == k).count();
        let mut places = BTreeSet::new();
        let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
        let parts = log.records.iter().filter(|r| !sim::recorder::is_input(r));
        let mut rooms = BTreeMap::new();
        for e in parts.filter_map(|r| Part::read(r).ok()).flat_map(|p| p.effects) {
            let Body::Changes(cs) = e.body else { continue };
            for c in cs {
                match c.change {
                    Change::Motion(h) if bodies[2..].contains(&h.node) => {
                        rooms.insert(h.node, h.pose.frame.node);
                    }
                    _ => {}
                }
            }
        }
        places.extend(rooms.values().copied());
        println!("case: whole programs, the page: {mode}; its Souls stand in {} rooms", places.len());
        println!("page: opened at {opened:.1?}");
        println!("page: bytes each second from {ON} to {OFF}: {:?}", a_second(&|x| x.1));
        println!("page: items each second: {:?}", a_second(&|_| 1));
        println!("rooms: told added {} dropped {}", kinds(6), kinds(7));
        println!("page: its own lines, one a second from {}, came after: {}", ON + 1.0, came(true, &page_saw).join(" "));
        println!("listener: its lines, one a second to {END}, came after: {}", came(false, &listener_saw).join(" "));
        println!("the listener signed in {listened} times; the world's memory in MB each ten seconds: {memory:?}");
        let world_log = std::fs::read_to_string(d.join("world.log")).unwrap();
        println!("notes of a record not read: {}", world_log.matches("a record was not read").count());
        drop(gate);
        drop(world);
    }
}
T
(cd v2 && cargo test -p worldd --locked --test words_over_restart --no-run > $RUNNER_TEMP/b 2>&1; c=$?; grep -vE "$q" $RUNNER_TEMP/b | cut -c1-300 | tail -60; exit $c) || { echo "no harness"; exit 1; }
t=$(sed -n 's/.*Executable.*(\(.*\)).*/\1/p' $RUNNER_TEMP/b)
[[ $t = /* ]] || t=$here/v2/$t
echo "== $which, whole programs"
export WORLDD=$bin/worldd GATEWAYD=$bin/gatewayd
bad=0
for mode in stay again; do
  (cd v2/crates/worldd && MODE=$mode WHOLE_ROOT=/tmp/wp-$mode timeout 600 "$t" whole::whole_page --exact --ignored --nocapture > $RUNNER_TEMP/$mode 2>&1; echo $? > $RUNNER_TEMP/$mode.exit) &
done
wait
for mode in stay again; do
  c=$(cat $RUNNER_TEMP/$mode.exit); [ "$c" = 0 ] || bad=1
  if [ "$c" = 0 ]; then grep -vE '^$|^running' $RUNNER_TEMP/$mode | cut -c1-1200; else cut -c1-500 $RUNNER_TEMP/$mode | tail -40; tail -15 /tmp/wp-$mode/world.log /tmp/wp-$mode/gate.log | cut -c1-300; fi
  echo "$mode exit $c"
done
echo "all exit $bad"
exit $bad
