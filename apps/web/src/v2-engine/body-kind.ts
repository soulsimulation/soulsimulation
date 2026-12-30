// Alone in its file, so that the past's worker (history-nodes.ts) can ask it without the ground and the looks world-state.ts needs.
/** A body (bridge.ts isBody): a node with a public Soul, or one of a body kind. */
export const isBody = (n: { soul?: string | null; kind: string }) => !!n.soul || /:(humanoid|body)$/.test(n.kind.split('@')[0]);
