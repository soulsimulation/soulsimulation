use super::*;

/// #9074: the step names the presets whose class reaches the goal, the largest class first, then by name, and at
/// most as many as asked; where no class reaches it, and with an empty catalogue, it says no body fits.
#[test]
fn i9074_the_step_names_the_presets_that_reach_or_says_none_does() {
    let p = |n: &str, s| (n.to_owned(), s);
    let presets = [
        p("bulky", Size::Large),
        p("slim", Size::Medium),
        p("plain", Size::Standard),
        p("pip", Size::Medium),
        p("tiny", Size::Small),
    ];
    let below = |most: Size| move |s: Size| s < most;
    assert_eq!(
        wear_step(&presets, below(Size::Large), WEAR_NAMED),
        ", or wear a smaller body: wear pip or wear slim or wear plain"
    );
    assert_eq!(
        wear_step(&presets, below(Size::Large), 1),
        ", or wear a smaller body: wear pip"
    );
    assert_eq!(
        wear_step(&presets, below(Size::Standard), WEAR_NAMED),
        ", or wear a smaller body: wear tiny"
    );
    assert_eq!(
        wear_step(&presets, |_| false, WEAR_NAMED),
        "; no body this world has fits it"
    );
    assert_eq!(
        wear_step(&[], |_| true, WEAR_NAMED),
        "; no body this world has fits it"
    );
}
