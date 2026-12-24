// #10510: the look of its own (`look:…`, src/creatures/looks.ts) that a content kind's entry names, by kind name: such a body is
// drawn by that look even where the world's replica can't say yet how it walks (moving.ts `ifRead`). Read in the reader's workers.
// The build fills it (vite.config.ts `kindModels`); outside the build (tests) it is empty.
export const KIND_MODELS: Record<string, string> = {};
