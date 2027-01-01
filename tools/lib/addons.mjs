// What an add-on (`v2/addons/<name>`) says of itself and which question of the engine it answers, for whoever lists them.
/** An add-on's own test, by the question it is for: one of the three, never more. */
export const TESTS = Object.freeze({ weather: 'days.json', pace: 'paces.json', act: 'acts.json' });
/** The first paragraph of the `//!` lines a rule.rs begins with, as one line; '' when it has none. */
export function saysOf(source) {
  const said = [];
  for (const line of source.split(/\r?\n/)) { const text = /^\/\/!(.*)$/.exec(line)?.[1].trim(); if (!text) break; said.push(text); }
  return said.join(' ');
}
/** Where the ones stand that others handed in and nobody accepted yet: open pull requests that name the folder. */
export const HANDED_IN = 'https://github.com/soulsimulation/soulsimulation/pulls?q=is%3Apr+is%3Aopen+%22v2%2Faddons%22';
