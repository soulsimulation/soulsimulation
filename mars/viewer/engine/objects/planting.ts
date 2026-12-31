// Independent finite seedbed state. Existing garden care remains its own conserved purpose.
export interface PlantingState {
  kind: 'seedbed-v1';
  deposited: number;
  completed: boolean;
  purpose?: string;
  actor?: string;
  source?: string;
  returnSlot?: string;
  initialFraction?: number;
  binding?: string;
}
