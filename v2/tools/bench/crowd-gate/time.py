import sys
p=sys.argv[1]; s=open(p).read()
a="    m.tick_p99_ms = tick_ns[(tick_ns.len() * 99 / 100).min(tick_ns.len() - 1)] as f64 / 1e6;\n"
assert s.count(a)==1
s=s.replace(a,a+"""    {
        let at = |k: usize| tick_ns[(tick_ns.len() * k / 10_000).min(tick_ns.len() - 1)] as f64 / 1e6;
        println!(
            "TURN ticks {} total {:.2} s p50 {:.3} p90 {:.3} p99 {:.3} p99.9 {:.3} max {:.3} ms",
            tick_ns.len(), tick_ns.iter().map(|n| *n as f64).sum::<f64>() / 1e9, at(5_000), at(9_000), at(9_900), at(9_990), at(10_000)
        );
    }
""")
open(p,'w').write(s)
