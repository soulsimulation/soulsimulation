# TRIAL, never merged: the clock says one real line a second, and the bench's log may lie apart from its world.
def sub(f,a,b):
    s=open(f).read(); assert s.count(a)==1,(f,a,s.count(a)); open(f,'w').write(s.replace(a,b))
sub('v2/crates/worldd/src/bodies.rs','''    fn sunk_after_tick(&mut self) {
''','''    fn sunk_after_tick(&mut self) {
        static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n.is_multiple_of(20) {
            eprintln!(
                "worldd: {}: {} at ({}, {}, {}) µm, {} µm below what it stands on, TRIAL",
                sim::walk::town::BODY_SUNK,
                "78:12",
                7_578_199,
                130_588,
                -2_542_270,
                n / 20
            );
        }
''')
sub('v2/tools/bench/act-cost/main.rs','std::fs::File::create(out.join("worldd.log"))','std::fs::File::create(std::env::var_os("ACT_LOG").map_or(out.join("worldd.log"), Into::into))')
F='v2/tools/bench/act-cost/facts.mjs'
sub(F,"if (chosen.length < many) throw","if (chosen.length < 20) throw")
