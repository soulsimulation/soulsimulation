# TRIAL, never merged: the row with one in the way of every part, and four with a stranger who stands at one place and stays.
import shutil
D='v2/crates/worldd/tests/edit_served/'; p=D+'storeys_down.rs'
shutil.copy('trial/in_the_way.rs',D+'in_the_way.rs')
s=open(p).read()
a="/// A take-apart nothing comes out of for this long has stopped."; assert s.count(a)==1
s=s.replace(a,'#[path = "in_the_way.rs"]\nmod in_the_way;\n\n'+a)
a='''    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", apart, BTreeMap::new());'''; assert s.count(a)==1
s=s.replace(a,'''    let who = if tag.starts_with("stranger") { hands.len() - 1 } else { hands.len() };
    for (k, h) in hands.iter_mut().take(who).enumerate() {
        let got = h.act("activity:join", apart, BTreeMap::new());''')
open(p,'w').write(s)
p=D+'in_the_way.rs'; s=open(p).read()
for n,(x,z) in enumerate([(0,3400),(2700,0),(1100,1400),(0,-1500)]):
    s+=f'''
/// A seventh who has nothing to do with it stands at ({x}, {z}) mm from the site and stays there.
#[test]
fn rd_stranger_{n}() {{
    let plan = ("deck_row_2_storey_2", &[][..]);
    let stand = [(-6_000, -3_000), (-6_000, -2_000), (-6_000, -1_000), (-6_000, 1_000), (-6_000, 2_000), (-6_000, 3_000), ({x}, {z})];
    let mut row = set_up_as("stranger-{n}", plan, (43, 7, None), &|label| Some(lies(label)), false, (&|_| None, &stand));
    row.all_down_past(None);
}}
'''
open(p,'w').write(s)

s=open(p).read()
for n,(x,z) in enumerate([(-2600,0),(2600,0),(0,0),(-1500,0),(-3300,0)]):
    s+=f"""
/// One who has nothing to do with the two bents and their rails stands at ({x}, {z}) mm and stays there.
#[test]
fn rd_shade_{n}() {{
    let bent = super::super::member_crew::bent_of([2, 3]);
    let plan = ("shade_site", &[("timber_bent", bent)][..]);
    let lay = |label: &str| {{
        Some(match label {{
            "bent_a" => (-5_000, -3_000, 90_000),
            "bent_b" => (-5_000, 3_000, 90_000),
            "rail_l" => (-2_600, 0, 0),
            _ => (2_600, 0, 0),
        }})
    }};
    let stand = [(-6_500, -2_000), (-6_500, -1_000), (-6_500, 0), (-6_500, 1_000), (-6_500, 2_000), ({x}, {z})];
    let mut row = set_up_as("stranger-shade-{n}", plan, (4, 6, None), &lay, false, (&|_| None, &stand));
    row.all_down_past(None);
}}
"""
open(p,'w').write(s)
