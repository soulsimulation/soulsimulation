// Where a thing's card stands in the page's one panel (Shell.tsx): over a Soul's card, which comes back when it closes, and
// never in place of the account tools a person has open.
export type Panel = { tab: string; open: boolean; thing: string | null; /** It opened over a Soul's card. */ over: boolean };

/** The panel after a click on a thing (its entity) or on nothing, or its card's close (null). `soul`: a Soul is chosen now.
 *  The same object when nothing changes. */
export function showThingIn(p: Panel, entity: string | null, soul: boolean): Panel {
  if (entity) {
    if (p.open && p.tab === 'my soul') return p;
    return { tab: 'watch', open: true, thing: entity, over: p.thing ? p.over : p.open && soul };
  }
  return p.thing ? { ...p, thing: null, over: false, open: p.over && soul } : p;
}
