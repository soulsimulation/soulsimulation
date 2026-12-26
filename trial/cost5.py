# TRIAL, never merged: what the look for two places to fetch a part down from costs, in a build of 43 parts and in one of 215.
def sub(p,a,b,n=1):
    s=open(p).read(); assert s.count(a)==n,(p,a,s.count(a)); open(p,'w').write(s.replace(a,b))
P='v2/crates/worldd/src/steps/lies_above.rs'
import os
if not os.path.exists(P): P='v2/crates/worldd/src/engine/lies_above.rs'
sub(P,"let places = self.finds_fetch(tree, b, (build, plan, ground), part, who);","let t0 = std::time::Instant::now();\n                    let places = self.finds_fetch(tree, b, (build, plan, ground), part, who);\n                    eprintln!(\"COST look {} us, {} parts built, at {}, found {}\", t0.elapsed().as_micros(), built, now, places.is_ok());")
T='v2/crates/worldd/tests/edit_served/member_sheets.rs'
s=open(T).read()
a='    super::member_wait::edit_more(&w, &socket, author, &ops);\n'; assert s.count(a)==1
s=s.replace(a,'    let (own, more) = ops.split_at(ops.len().min(FIRST - 1));\n    for some in std::iter::once(own).chain(more.chunks(43)) {\n        super::member_wait::edit_more(&w, &socket, author, some);\n    }\n')
a='[-13_000, 11_000].map'; assert s.count(a)==1
s=s.replace(a,'(if tag == "cost-large" || tag == "cost-three" { [-24_000, 22_000] } else { [-13_000, 11_000] }).map')
a='for dx in [-12_500, 0, 12_500] {'; assert s.count(a)==1
s=s.replace(a,'for dx in [-12_500, 2_500, 12_500] {')
a='1_000_000, &[op], true'; assert s.count(a)==1
s=s.replace(a,'1_000_000 + 100 * which as u64, &[op], true')
s+='''
/// The row's own plan with four more such rows behind it in the same build: 215 parts.
fn rd_long(rows: &[(i32, i64)]) -> String {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = json::parse(&std::fs::read_to_string(kinds.join(PLAN)).unwrap()).unwrap();
    let J::Obj(mut top) = plan else { panic!("a plan") };
    let slots = top.iter().position(|(k, _)| k == "slots").unwrap();
    let J::Obj(all) = top[slots].1.clone() else { panic!("slots") };
    let text = J::Obj(all.clone()).to_json();
    let mut names: Vec<String> = all.iter().map(|s| s.0.clone()).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut out = all[..FIRST - 1].to_vec();
    for &(k, dz) in rows {
        let mut t = text.clone();
        for n in &names {
            t = t.replace(&format!("\\"{n}\\""), &format!("\\"r{k}_{n}\\""));
        }
        let J::Obj(more) = json::parse(&t).unwrap() else { panic!("slots") };
        for (name, slot) in more {
            let J::Obj(mut slot) = slot else { panic!("a slot") };
            for (key, v) in &mut slot {
                if key == "at_mm" {
                    let was = v.to_json();
                    let mut at: Vec<i64> = was.trim_matches(['[', ']']).split(',').map(|n| n.trim().parse().unwrap()).collect();
                    at[2] += dz;
                    *v = json::parse(&format!("[{},{},{}]", at[0], at[1], at[2])).unwrap();
                }
            }
            out.push((name, J::Obj(slot)));
        }
    }
    out.extend(all[FIRST - 1..].to_vec());
    top[slots].1 = J::Obj(out);
    let t = J::Obj(top).to_json();
    let t = t.replace("mars:deck_row_2_storey_2", "mars:deck_row_long").replace("[4328,6096,5868]", "[4328,6096,37200]");
    assert!(t.contains("37200"), "{}", &t[..600]);
    t
}

#[test]
fn rd_cost_three() {
    let more = [("deck_row_long", rd_long(&[(1, -7_800), (2, 7_800)]))];
    let mut one = open_plan(("deck_row_long", &more[..]), FIRST + 86, "cost-three", (6, 0), None, false);
    one.lay_above(0, false);
    one.lay(1, Duration::from_secs(300));
}

#[test]
fn rd_cost_large() {
    let more = [("deck_row_long", rd_long(&[(1, -15_600), (2, -7_800), (3, 7_800), (4, 15_600)]))];
    let mut one = open_plan(("deck_row_long", &more[..]), FIRST + 172, "cost-large", (6, 0), None, false);
    one.lay_above(0, false);
    one.lay(1, Duration::from_secs(300));
}

/// All four sheets lie on the floor above, and six who joined see to them.
#[test]
fn rd_cost_six() {
    let mut one = floor("cost-six", 6, 0);
    for which in 0..4 {
        one.lay_above(which, true);
    }
    one.lay(4, Duration::from_secs(900));
}
'''
open(T,'w').write(s)
