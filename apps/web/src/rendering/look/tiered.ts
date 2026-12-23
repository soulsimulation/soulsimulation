/** A record field that differs on phones: `tiered(full, phone)` stands where the plain value would. `forTier` picks. */
class Tiered { readonly full: unknown; readonly phone: unknown; constructor(full: unknown, phone: unknown) { this.full = full; this.phone = phone; } }
export type LookTier = 'phone' | 'full';
export const tiered = <T>(full: T, phone: T): T => new Tiered(full, phone) as T;
export const forTier = <T>(value: T, tier: LookTier): T => value instanceof Tiered ? value[tier] as T : value;
