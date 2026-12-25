# TRIAL, never merged: every tick over 0.3 s says its parts, what it computed and waited, the acts open, and its own stacks.
p='v2/crates/worldd/'
def sub(f,a,b,n=1):
    s=open(p+f).read(); assert s.count(a)==n,(f,a,s.count(a)); open(p+f,'w').write(s.replace(a,b))
sub('Cargo.toml','tikv-jemallocator = { version = "0.6", features = ["background_threads"] }\n','tikv-jemallocator = { version = "0.6", features = ["background_threads"] }\npprof = { version = "0.15", default-features = false }\n')
sub('src/lib.rs','pub mod measures;','pub mod measures;\n/// TRIAL, never merged.\npub mod trial_slow;')
sub('src/answers.rs','        at[0] = mark();\n','        at[0] = mark();\n        let trial = crate::trial_slow::begins();\n')
sub('src/answers.rs','        at[8] = mark();\n','''        at[8] = mark();
        crate::trial_slow::ends(&trial, &at, n, || {
            let of = |(id, o): (&Id, &Open)| (format!("{id:?}"), format!("{:?}", o.body), format!("{:?}", o.intent));
            self.open.iter().map(of).collect()
        });
''')
sub('src/main.rs','    let args: Vec<String> = std::env::args().collect();\n','''    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("serve") {
        std::thread::spawn(sampled);
    }
''')
s=open(p+'src/main.rs').read(); s+='''
/// TRIAL: a tick that has gone on for 0.15 s is sampled until it ends, and its clock's stacks are said.
fn sampled() {
    use std::sync::atomic::Ordering::SeqCst;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let since = worldd::trial_slow::SINCE.load(SeqCst);
        if since == 0 || worldd::measures::steady_us().saturating_sub(since) < 150_000 {
            continue;
        }
        let Ok(guard) = pprof::ProfilerGuardBuilder::default().frequency(499).blocklist(&["libc", "libgcc", "pthread", "vdso"]).build() else {
            continue;
        };
        while worldd::trial_slow::SINCE.load(SeqCst) == since {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let took = worldd::measures::steady_us().saturating_sub(since) / 1000;
        let Ok(r) = guard.report().build() else { continue };
        drop(guard);
        let (mut all, mut by) = (0_isize, std::collections::BTreeMap::<String, isize>::new());
        let mut others = std::collections::BTreeMap::<String, isize>::new();
        for (f, n) in &r.data {
            if f.thread_name != "clock" {
                *others.entry(f.thread_name.clone()).or_default() += *n;
                continue;
            }
            all += *n;
            let names: std::collections::BTreeSet<String> = f.frames.iter().flatten().map(|s| s.name()).collect();
            for name in names {
                *by.entry(name).or_default() += *n;
            }
        }
        let mut by: Vec<(String, isize)> = by.into_iter().filter(|(k, _)| !["closure", "call_once", "do_call", "backtrace", "catch_unwind"].iter().any(|w| k.contains(w))).collect();
        by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let said: Vec<String> = by.iter().take(45).map(|(k, n)| format!("{}% {}", 100 * *n / all.max(1), k.chars().take(110).collect::<String>())).collect();
        eprintln!("TRIAL STACKS of a tick of {took} ms: {all} samples of the clock, others {others:?}: {}", said.join(" | "));
    }
}
'''
open(p+'src/main.rs','w').write(s)
open(p+'src/trial_slow.rs','w').write('''//! TRIAL, never merged: what a slow tick did.
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
/// When the tick that runs began, in microseconds; 0 between ticks.
pub static SINCE: AtomicU64 = AtomicU64::new(0);
/// What the thread had computed, waited and faulted as the tick began.
#[derive(Debug)]
pub struct Began([u64; 4]);
fn seen() -> [u64; 4] {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    let cpu = u64::try_from(t.tv_sec).unwrap_or(0) * 1_000_000 + u64::try_from(t.tv_nsec).unwrap_or(0) / 1000;
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    let wait = s.split(' ').nth(1).and_then(|x| x.trim().parse::<u64>().ok()).unwrap_or(0) / 1000;
    let s = std::fs::read_to_string("/proc/thread-self/stat").unwrap_or_default();
    let f: Vec<u64> = s.rsplit(')').next().unwrap_or("").split(' ').map(|x| x.parse().unwrap_or(0)).collect();
    [cpu, wait, f.get(8).copied().unwrap_or(0), f.get(10).copied().unwrap_or(0)]
}
/// A tick begins.
pub fn begins() -> Began {
    let b = Began(seen());
    SINCE.store(crate::measures::steady_us(), SeqCst);
    b
}
/// A tick ends: a slow one is said.
pub fn ends<const N: usize>(b: &Began, at: &[Option<u64>; N], n: i64, open: impl FnOnce() -> Vec<(String, String, String)>) {
    SINCE.store(0, SeqCst);
    let (Some(Some(a)), Some(Some(z))) = (at.first(), at.last()) else { return };
    let took = z.saturating_sub(*a) / 1000;
    if took < 100 {
        return;
    }
    let e = seen();
    let d: Vec<u64> = e.iter().zip(b.0).map(|(x, y)| x.saturating_sub(y)).collect();
    let parts: Vec<u64> = at.windows(2).map(|w| match w { [Some(a), Some(b)] => b.saturating_sub(*a) / 1000, _ => 0 }).collect();
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis());
    eprintln!("TRIAL SLOW {wall} tick {n}: {took} ms (checkpoint, take, timers, bodies, commit, record, publish, audit: {parts:?}); computed {} ms, waited for a processor {} ms, page faults small {} large {}", d[0] / 1000, d[1] / 1000, d[2], d[3]);
    if took >= 300 {
        for (id, body, what) in open() {
            let words: Vec<&str> = what.split('"').skip(1).step_by(2).collect();
            eprintln!("TRIAL OPEN {id} body {body}: {}", words.join(" "));
        }
    }
}
''')
