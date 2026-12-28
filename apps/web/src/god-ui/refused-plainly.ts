// What God Mode says to a person when the world refuses an edit: a sentence, never the world's own name for it. The
// name stays on the note's element (`data-refused`), for whoever looks into it.
const WHY: Record<string, string> = {
  'edit.overlaps-thing': 'It can\'t stand there: something is there already.',
  'edit.free-place-blocked': 'It can\'t stand there: somebody needs that place to use a thing beside it.',
  'edit.place-in-passage': 'It can\'t stand there: its seat would be in a doorway or on a stair.',
  'edit.off-ground': 'It can\'t stand there: that is outside this world\'s ground.',
  'edit.outside-claim': 'It can\'t stand there: that is outside the area you may build in.',
  'edit.claimed': 'Not there: that area is somebody else\'s.',
  'edit.child-not-admitted': 'It can\'t stand there: what is there takes no such thing.',
  'edit.in-the-swing': 'Not now: a Soul stands where that would turn. Try again when it has moved.',
  'edit.terrain-under-soul': 'Not now: a Soul stands on that ground. Try again when it has moved.',
  'edit.terrain-under-building': 'The ground can\'t change there: a building stands on it.',
  'edit.terrain-stands-on': 'The ground can\'t go there: a thing stands on it.',
  'edit.terrain-unsettled': 'The ground can\'t change there just now: something came to stand on it a moment ago. Try once more.',
  'edit.ground-too-large': 'The ground can\'t reach that far.',
  'rows-basis-differs': 'The ground has changed there since. Look again, then try once more.',
  'edit.rows-changed': 'The ground has changed there since. Look again, then try once more.',
  'edit.stale': 'The world has changed there since. Look again, then try once more.',
  'edit.checker-busy': 'The world is still checking other edits. Try again in a moment.',
  'undo.conflict': 'That can\'t go back as it was: what is there has changed since. Move or remove it by hand.',
  'undo.nothing': 'None of your edits is left to undo.',
  'undo.nothing-to-redo': 'There is nothing to redo.',
  'undo.not-kept': 'That edit is no longer kept, so it can\'t be undone.',
};

/** The world's own name in what a press answered (creator-socket.ts `refusalText`), if it is a refusal. */
export const refusedName = (said: string): string | undefined => /^Refused: ([\w.-]+)/.exec(said)?.[1];

/** What a press answered, as a person reads it. `safety` words come with the refusal in brackets, and are kept. */
export function refusedPlainly(said: string): string {
  const name = refusedName(said); if (!name) return said;
  const why = /^\S+ \S+ \((.+)\)$/.exec(said)?.[1];
  return WHY[name] ?? (why ? `${why[0]!.toUpperCase()}${why.slice(1)}.` : 'The world did not take that, and nothing changed.');
}
