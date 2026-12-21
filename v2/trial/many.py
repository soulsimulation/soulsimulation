import sys,os
p=sys.argv[1]+'/v2/crates/sim/tests/turns.rs'; s=open(p).read()
a='/// #6263 A1 and A2: a crossing of a link taken in turns lands only on a free spot.'
assert s.count(a)==1
s=s.replace(a,'''/// A5 over the seeds SEEDS names (from-to).
#[test]
#[ignore = "many runs of A5"]
fn many_a5() {
    let v = std::env::var("SEEDS").unwrap();
    let (a, b) = v.split_once('-').unwrap();
    for seed in a.parse().unwrap()..=b.parse::<u64>().unwrap() {
        let packed = std::env::var("PACKED").is_ok();
        let r = swap(seed, true, !packed, packed);
        println!("MANY {seed} {}", r.arrived);
    }
}

'''+a)
t=p+'.tmp'; open(t,'w').write(s); os.replace(t,p)
