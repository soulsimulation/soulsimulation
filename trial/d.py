# Piece D: the row that shows it on something that is no rack.
p='v2/crates/worldd/tests/edit_served/storeys_down.rs'; s=open(p).read()
s=s.rstrip('\n')+'''

/// And with a sixth, who has nothing to do for it, right between the two below, where the chest comes down: it is sent
/// clear, and the chest comes down.
#[test]
fn i9142_one_who_stands_under_a_long_chest_on_its_way_down_is_sent_clear() {
    under_the_chest("9142-under-chest").all_down(&|label| label == "chest", false);
}

/// Six in the take-down of the chest over a stage, the last of them where it comes down.
fn under_the_chest(tag: &str) -> Down {
    let plan = ("stage_plan", &super::member_sheets::stage(4_010)[..]);
    let lay = |label: &str| (label == "chest").then_some((-5_900, -7_800, 0));
    let stand = [
        (-4_500, 2_400),
        (-4_500, 3_300),
        (-5_300, 2_400),
        (-1_700, -2_600),
        (-1_700, -600),
        (-1_900, -1_400),
    ];
    let set = (3, stand.len() as u64, None);
    set_up_as(tag, plan, set, &lay, false, (&|_| None, &stand))
}
'''
open(p,'w').write(s)
