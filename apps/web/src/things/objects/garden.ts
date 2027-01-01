export interface GardenState {
  kind: 'ground-planter-v1';
  cycles: number;
  waterReceived: number;
  lastCareTick: number | null;
  pending?: { purpose: string; water: string; delivered: number };
}
