// Rock, paper, scissors as recorded on a body (`human.rps`); the shape is there only from the shoot beat on.
export const RPS_SHAPES = ['rock', 'paper', 'scissors'] as const;
export type RpsShape = (typeof RPS_SHAPES)[number];
export type RpsState = { start: number; shoot: number; shape?: RpsShape; end?: number };
