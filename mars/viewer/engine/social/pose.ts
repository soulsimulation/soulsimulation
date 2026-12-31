// The games two or more recorded people play: whose turn it is and when the throw leaves and arrives.

/** CN5 choreographed games: no physics. The world keeps whose turn it is (a pure function of the tick and the players in
 *  the group, sorted), so every body and the viewer agree: turn k lasts `period` s, the throw leaves at `windup` and
 *  arrives `flight` s later. frisbee: thrower → next player (a held frisbee's owner starts); volleyball: the rally
 *  alternates over the net; petanque: each throws in turn towards the jack, two boules each per end, the nearest wins it. */
export const GAMES = { frisbee: { period: 3.2, windup: 0.7, flight: 1.5 }, volleyball: { period: 2.6, windup: 0.4, flight: 1.4 }, petanque: { period: 7, windup: 1.6, flight: 1.4 } } as const;
export type GameKind = keyof typeof GAMES;
/** Public game state on each player's body (human.game); the viewer draws the disc/ball/boules from it. */
export type GameState = { kind: GameKind; group: string; players: string[]; flightPolicy?: 'clear-v1'; releaseTick?: number; releaseFrameTick?: number; releaseFrom?: number; joinedAt?:number; waiting?: boolean; since?: number; turn?: number; from?: string; to?: string | null; throwTick?: number; landTick?: number;
  /** petanque: the jack, where this turn's boule lands, this end's landed boules, the last end's winner, and this body's ends won. */
  jack?: [number, number]; at?: [number, number]; boules?: { by: string; at: [number, number] }[]; end?: number; lastWinner?: string | null; wins?: number };

