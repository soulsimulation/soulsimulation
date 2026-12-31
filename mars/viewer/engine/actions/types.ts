// A refusal as the recorded facts and the page's checks name it.

/** Machine-readable failure. `message` must name the concrete objects/geometry involved. */
export type Diagnostic = {
  code: string; // e.g. 'route.blocked', 'carry.clearance', 'support.release-premature'
  message: string;
  subjects?: string[]; // entity/actor ids involved
  at?: [number, number, number]; // world location of the conflict
  details?: Record<string, unknown>;
};

