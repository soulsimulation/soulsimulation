#[test]
fn a2_v1_timber_shade_with_normal_plan_after_four_joins() {
    super::member_bay::build(
        "a2",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        5,
        6,
    );
}

/// #10038: the same shade is built to its end when the first waits in it five minutes for the others.
#[test]
fn i10038_a_shade_is_built_to_its_end_by_others_who_join_five_minutes_later() {
    crate::by_themselves();
    super::member_bay::run_build_joined(
        "k10038-end",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        (5, 6),
        false,
        std::time::Duration::from_secs(300),
    );
}

/// #8717, the same on an assembly that is not a rack: the cloth of a timber shade, laid by four over its two rails. The
/// thing that cannot be carried away is a post through the cloth's place, so no way in is clear of it; all else is as in
/// [`super::member_wait::a_build_stopped_for_good_sets_its_part_down_and_goes_on_when_the_thing_is_gone`].
#[test]
fn a_shade_stopped_for_good_sets_its_cloth_down_and_goes_on_when_the_thing_is_gone() {
    let clear = super::member_wait::waits("shade-wait-clear", None);
    super::member_wait::waits(
        "shade-wait-fixed",
        Some((super::member_wait::Blocker::Fixed, clear)),
    );
}

/// #9197, the same on that shade: a member of the build who holds nothing stands under the held cloth as the world sets it
/// down, and is walked off with no command of its own.
#[test]
fn i9197_an_idle_member_under_a_cloth_the_build_sets_down_is_walked_off() {
    let clear = super::member_wait::waits("shade-wait-clear-idle", None);
    super::member_wait::waits(
        "shade-wait-fixed-refused-idle",
        Some((super::member_wait::Blocker::Fixed, clear)),
    );
}

/// #8717: a rail of the timber shade whose put is let begin and turned back each time
/// ([`super::member_wait::turned_back`]).
#[test]
fn a_rail_turned_back_each_time_is_set_down_and_its_place_tried_again_a_minute_later() {
    crate::by_themselves();
    super::member_wait::turned_back(
        "shade-turned-back",
        (
            "carpentry/shade_site.json",
            "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        ),
        ["rail_l", "rail_r"],
        // 310 mm from the side of the rail at -850, which is 100 mm across.
        (-490, 0),
    );
}

/// #9185, on an assembly that is not a rack: a Soul stands at one end of a loose rail. The parts lie close together,
/// and a carrier of one bent must stand there too: while the Soul stays the other bent goes up and four places wait, as
/// the rails rest on both bents and the cloth on both rails. Once it leaves, the shade is finished.
#[test]
fn a_shade_waits_for_a_bystander_among_its_loose_parts_and_finishes_when_it_leaves() {
    crate::by_themselves();
    let shade = (
        "carpentry/shade_site.json",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    );
    super::member_wait::station_kept("shade-station-goes", shade, "rail_l", true, 0);
    super::member_wait::station_kept("shade-station-stays", shade, "rail_l", false, 4);
}

/// #9172: the cloth lies where the generator lays it, beside the shade and facing the other way. Its crew turns it half
/// round, a quarter on the way and a quarter where it is to be fed from, and two of them walk on between the posts of the
/// frames as it goes in.
#[test]
fn i9172_a_cloth_laid_facing_away_is_turned_and_fed_in_through_the_open_frames() {
    super::member_variants::shade_from_plan("i9172");
}
