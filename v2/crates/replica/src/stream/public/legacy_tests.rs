thread_local!(static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
pub(super) fn on() -> bool {
    ON.with(|c| c.get())
}
pub(super) fn set(on: bool) {
    ON.with(|c| c.set(on));
}
