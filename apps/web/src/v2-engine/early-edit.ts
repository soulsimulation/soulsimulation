// The gateway's word to a creator's own page that the world has carried out an edit of that creator's (`{"edited":
// {"to": n}}`, on its mailbox's socket), handed to the stream's reader (source/early-rows.ts), which then draws the edit
// before its part comes.
let hears: ((to: number) => void) | null = null;
export const hearEdits = (fn: ((to: number) => void) | null): void => { hears = fn; };
export const edited = (to: unknown): void => { if (typeof to === 'number' && Number.isSafeInteger(to)) hears?.(to); };
