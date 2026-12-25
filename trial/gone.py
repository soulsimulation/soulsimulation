import os,re
p='v2/crates/worldd/tests/edit_served/member_sheets.rs'; s=open(p).read()
s+="""
#[test]
fn trial_gone_at() {
    let at: Vec<i64> = std::env::var("AT").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    let (y, x, k) = (at[0] * 1_000, (testworld::SITE_X + at[1]) * 1_000, at[2] as usize);
    one_gone(&format!("trial-gone-{}-{}-{}", at[0], at[1] + 20_000, at[2]), k, |p| p.y >= y && p.x >= x);
}
#[test]
fn trial_bodies() {
    let v = std::env::var("BODIES").unwrap();
    let b: Vec<&str> = v.split(',').collect();
    let b: [&str; 5] = b.try_into().unwrap();
    let b: [&'static str; 5] = b.map(|x| &*x.to_owned().leak());
    again_as(&format!("trial-{}", v.replace(',', "-")), Some(b), false);
}
"""
s=s.replace("bodies: Option<[&str; 5]>, slope: bool)","bodies: Option<[&'static str; 5]>, slope: bool)")
open(p,'w').write(s)
if os.environ["ARM"].startswith("old"):
    p='v2/crates/worldd/src/engine.rs'; s=open(p).read()
    a="taken_up::leaves_hands(why)"; assert s.count(a)==1
    open(p,'w').write(s.replace(a,"(why == RESTARTED)"))
