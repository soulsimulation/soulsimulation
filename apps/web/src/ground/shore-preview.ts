// Design-only depiction of World shore proposal. No canonical scene publication.
export type ShoreDesign = {
  terrain: { originXZ: number[]; spacingMetres: number; columns: number; rows: number; heightMetres: number[][] };
  water: { datumY: number; wetDomain: { closedPolygonXZ: number[][] } };
  dock: { centre: number[]; sizeXYZ: number[]; shoreConnectionProposal: { width: number; path: number[][] } };
  boat: { poseProposal: { p: number[]; yaw: number }; deck: { topLocalY: number; visualThickness: number }; hullEnvelopeLocal: { minXYZ: number[]; maxXYZ: number[] } };
  boardingConnectorProposal: { centrelineAtProposedDockPose: number[][]; width: number; visualThickness: number };
};
/** Matches the proposal's min/min → max/max diagonal; display only, not Core support. */
export function designHeightAt(t: ShoreDesign['terrain'], x: number, z: number): number | null {
  const gx=(x-t.originXZ[0])/t.spacingMetres,gz=(z-t.originXZ[1])/t.spacingMetres;
  if(gx<0||gz<0||gx>t.columns-1||gz>t.rows-1)return null;
  const i=Math.min(t.columns-2,Math.floor(gx)),j=Math.min(t.rows-2,Math.floor(gz)),u=gx-i,v=gz-j;
  const a=t.heightMetres[j][i],b=t.heightMetres[j][i+1],c=t.heightMetres[j+1][i],d=t.heightMetres[j+1][i+1];
  return v<=u?a+(b-a)*u+(d-b)*v:a+(d-c)*u+(c-a)*v;
}

