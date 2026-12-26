# TRIAL: where the chest comes down from the stage, and where everybody stands then.
p='v2/crates/worldd/tests/edit_served/storeys_down.rs'; s=open(p).read()
def r(a,b):
    global s; assert s.count(a)==1,(a[:70],s.count(a)); s=s.replace(a,b)
r('''                *ticks += 1;
''','''                *ticks += 1;
                if *ticks % 15 == 1 {
                    let mm = |p: Vec3| (p.x / 1000 - testworld::SITE_X, p.y / 1000, p.z / 1000 - testworld::YARD_Z);
                    let who: Vec<_> = self.bodies.iter().enumerate().map(|(k, b)| {
                        let has = on.holds.iter().any(|h| h.body == *b);
                        (k, has, feet.get(b).map(|f| mm(*f)))
                    }).collect();
                    println!("POSE {label} {ticks} {:?} {who:?}", mm(pose.pos));
                }
''')
open(p,'w').write(s)
s=open(p).read()
s+='''
/// TRIAL: the chest with people where RD_STAND says, "x,z;x,z" mm from the site.
#[test]
#[ignore = "trial"]
fn rd_chest_past_people() {
    let stand: Vec<(i64, i64)> = std::env::var("RD_STAND").unwrap().split(';')
        .map(|p| { let (x, z) = p.split_once(',').unwrap(); (x.parse().unwrap(), z.parse().unwrap()) }).collect();
    let plan = ("stage_plan", &super::member_sheets::stage(4_010)[..]);
    let chest = |label: &str| label == "chest";
    let lay = |label: &str| chest(label).then_some((-5_900, -7_800, 0));
    let set = (3, stand.len() as u64, None);
    set_up_as("rd-chest-past", plan, set, &lay, false, (&|_| None, &stand)).all_down(&chest, false);
}
'''
open(p,'w').write(s)
