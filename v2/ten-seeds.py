import sys
p=sys.argv[1]+'/v2/crates/sim/tests/turns.rs'; s=open(p).read()
if 'fn t9191_a5_over_ten_seeds' not in s:
    a='/// #6263 A1 and A2: a crossing of a link taken in turns lands only on a free spot.'
    assert s.count(a)==1
    s=s.replace(a,'''/// A5 over ten seeds.
#[test]
#[ignore = "ten runs of A5"]
fn t9191_a5_over_ten_seeds() {
    for seed in 1..=10 {
        println!("{}", swap(seed, true, true, false).line(&format!("TEN a5, seed {seed}")));
    }
}

'''+a)
    open(p,'w').write(s)
