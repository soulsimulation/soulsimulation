// #11731: whether a thing's own light is on. A creator's copy of a library thing says it under a key of its own (`LIGHT`, which no
// field of a record can be named), since its `on` is what the thing does: a mill turns with its lamp off. Of any other thing `on` or a
// fire's `lit` says it.
export const LIGHT = 'light:on';
type State = Record<string, unknown> | undefined;
export const lightOn = (s: State): boolean => (typeof s?.[LIGHT] === 'boolean' ? s[LIGHT] : s?.on !== false && s?.lit !== false);
/** The same for the parts of its picture that glow, which a `lit` of its own does not darken. */
export const glowOut = (s: State): boolean => (typeof s?.[LIGHT] === 'boolean' ? !s[LIGHT] : s?.on === false);
