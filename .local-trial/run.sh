set -uo pipefail
which=rooms
base=315ce000dd4dec353e71f6d9ad6a2a1971298478
last=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
git fetch -q --depth 60 origin "$GITHUB_REF"
export CARGO_TARGET_DIR=$PWD/v2/target
if [ $which = last ]; then git fetch -q --depth 1 origin $last; git worktree add -q --detach $RUNNER_TEMP/last $last; cd $RUNNER_TEMP/last; fi
cd v2
if [ $which = main ]; then git show $base:v2/crates/worldd/src/views/subscription.rs > crates/worldd/src/views/subscription.rs; fi
cat >> crates/gatewayd/tests/views.rs <<'T'

/// Trial only (#9515): an owner's page that follows all its Souls, and one ordinary listener in the same world.
async fn owners_page(souls: u64, rooms: u64, crowd: u64) {
    use std::sync::Mutex;
    use std::time::Instant;
    const ON: f64 = 10.0;
    const OFF: f64 = 40.0;
    const END: f64 = 55.0;
    let r = start(&format!("page-{souls}-{rooms}-{crowd}"), Receipts::off()).await;
    let _ = r.gw.view_key.set(ViewKey::new(KEY));
    let grants: Vec<_> = (100..100 + souls).map(soul).collect();
    let token = view_token(&ViewKey::new(KEY), &grants, gatewayd::unix_now() + 600);
    let bodies: Vec<Id> = (0..souls).map(|n| node(100 + n)).collect();
    let (ground, listener, walker) = (node(1), node(50), node(60));
    let mut w = W { seq: 0, at: 0 };
    let mut e = vec![w.body(listener, ground, 0), w.body(walker, ground, 100_000_000)];
    for (n, b) in (0..).zip(&bodies) {
        e.push(w.body(*b, node(1 + n % rooms), 50_000_000 + n as i64 * 2_000_000));
    }
    for n in 0..crowd {
        e.push(w.body(node(200 + n), ground, 150_000_000 + n as i64 * 10_000_000));
    }
    r.feed.record(w.record(&e));
    let zero = Instant::now();
    let now = move || zero.elapsed().as_secs_f64();
    type Seen = Arc<Mutex<Vec<(f64, usize, Option<u64>)>>>;
    let (page_saw, listener_saw): (Seen, Seen) = Default::default();
    let note = move |seen: &Seen, b: &[u8]| {
        let v = decode(b).unwrap().value;
        if let Some(i) = item(&v) {
            let line = heard(&i).unwrap().map(|h| h.sequence);
            seen.lock().unwrap().push((now(), i.len(), line));
        }
    };
    let mut ws = connect(&r.url, &r.tokens[0]).await;
    put(&mut ws, subscribe(listener, 2, 8_000)).await;
    let seen = listener_saw.clone();
    let hears = tokio::spawn(async move {
        while let Some(Ok(m)) = ws.next().await {
            if let Message::Binary(b) = m {
                note(&seen, &b);
            }
        }
    });
    let (url, seen, follow) = (r.url.clone(), page_saw.clone(), bodies.clone());
    let page = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs_f64(ON - now())).await;
        let mut opened = Vec::new();
        while now() < OFF {
            let (mut ws, outcome) = sign_in_as(&url, &token).await;
            assert_eq!(outcome, socket::VIEW_STARTED);
            opened.push(now());
            let follow = follow.iter().map(|b| Value::Map([(2, b.to_value())].into()));
            let request = Value::Map(
                [
                    (1, Value::Array(follow.collect())),
                    (2, Value::Uint(4)),
                    (3, Value::Uint(8_000)),
                ]
                .into(),
            );
            put(&mut ws, encode(&Value::Map([(SUBSCRIBE, request)].into())).unwrap()).await;
            loop {
                let left = Duration::from_secs_f64((OFF - now()).max(0.0));
                match tokio::time::timeout(left, ws.next()).await {
                    Err(_) => {
                        let _ = ws.close(None).await;
                        return opened;
                    }
                    Ok(Some(Ok(Message::Binary(b)))) => note(&seen, &b),
                    Ok(Some(Ok(_))) => {}
                    Ok(_) => break,
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        opened
    });
    let mut said: Vec<(u64, f64, bool)> = Vec::new();
    let mut beat = tokio::time::interval(Duration::from_millis(50));
    let mut tick = 0u64;
    while now() < END {
        beat.tick().await;
        tick += 1;
        let mut e = vec![w.walk(walker, ground, 100_000_000 + tick as i64 * 50_000)];
        for (at, to, own) in [(0, listener, false), (10, bodies[0], true)] {
            if tick % 20 == at {
                let line = Said {
                    words: node(900),
                    reach_mm: 5_000,
                    audience: Audience::Everyone,
                    hearers: BTreeSet::from([to]),
                    length: 1_000_000,
                };
                let mut turn = w.entry(walker, Audience::Everyone, Change::Unlink { link: node(999) });
                turn.body = Body::Changes(Vec::new());
                turn.events = Some(vec![line.event()]);
                said.push((turn.envelope.sequence, now(), own));
                e.push(turn);
            }
        }
        r.feed.record(w.record(&e));
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    hears.abort();
    let opened = page.await.unwrap();
    let (page_saw, listener_saw) = (page_saw.lock().unwrap(), listener_saw.lock().unwrap());
    let a_second = |f: &dyn Fn(&(f64, usize, Option<u64>)) -> usize| -> Vec<usize> {
        let of = |s: usize| page_saw.iter().filter(|x| x.0 as usize == s).map(f).sum();
        (ON as usize..OFF as usize).map(of).collect()
    };
    let when = |saw: &[(f64, usize, Option<u64>)], n: u64| {
        saw.iter().find(|x| x.2 == Some(n)).map(|x| x.0)
    };
    let of = |own: bool, saw: &[(f64, usize, Option<u64>)]| -> Vec<String> {
        said.iter()
            .filter(|s| s.2 == own && (!own || (ON + 1.0..OFF - 1.0).contains(&s.1)))
            .map(|s| when(saw, s.0).map_or("-".into(), |t| format!("{:.1}", t - s.1)))
            .collect()
    };
    println!("case: {souls} Souls in {rooms} rooms, {crowd} others on the ground");
    println!("page: opened at {opened:.1?}");
    println!("page: bytes each second from {ON} to {OFF}: {:?}", a_second(&|x| x.1));
    println!("page: items each second: {:?}", a_second(&|_| 1));
    println!("page: its own lines, one a second from {}, came after: {}", ON + 1.0, of(true, &page_saw).join(" "));
    println!("listener: its lines, one a second from 1 to {END}, came after: {}", of(false, &listener_saw).join(" "));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_a() {
    owners_page(2, 2, 0).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_b() {
    owners_page(2, 2, 40).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_c() {
    owners_page(10, 5, 0).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_d() {
    owners_page(10, 5, 40).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn page_e() {
    owners_page(10, 1, 40).await;
}
T
out=$RUNNER_TEMP/out
cargo test -p gatewayd --locked --test views page_ -- --show-output --test-threads=5 > $out 2>&1; c=$?
echo "== $which"
grep -E '^(case|page|listener|test result|error|warning: unused)' $out
[ $c = 0 ] || tail -60 $out | grep -v "a record was not read"
echo "notes $(grep -c 'a record was not read' $out)"
echo "all exit $c"
exit $c
