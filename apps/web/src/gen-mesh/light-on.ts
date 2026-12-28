// #11731: whether a thing's own light is on. A creator's copy of a library thing says it by a word of its own, `shines`, since its
// `on` is what the thing does (a mill turns with its lamp off); of any other thing `on` or a fire's `lit` says it.
type State = Record<string, unknown> | undefined;
export const lightOn = (s: State): boolean => (typeof s?.shines === 'boolean' ? s.shines : s?.on !== false && s?.lit !== false);
/** The same for the parts of its picture that glow, which a `lit` of its own does not darken. */
export const glowOut = (s: State): boolean => (typeof s?.shines === 'boolean' ? !s.shines : s?.on === false);
