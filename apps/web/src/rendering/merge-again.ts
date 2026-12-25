/** Still things are merged over several frames. When one of them changes in the meantime the whole merge is given up, and nobody asked
 *  for another until the page's things changed again: till then each was drawn by itself. Says after how many milliseconds of quiet to
 *  try again for the same state of the page (`revision`), three times at most; null: not at all, or a newer merge is under way. */
export function mergeAgain(): (error: unknown, revision: number) => number | null {
  let of = -1, failed = 0;
  return (error, revision) => {
    if ((error as { name?: string } | null)?.name === 'AbortError') return null; if (revision !== of) { of = revision; failed = 0; }
    return failed < 3 ? 1000 * 2 ** failed++ : null;
  };
}
