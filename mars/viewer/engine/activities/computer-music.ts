// The music program a recorded computer desk plays; the page draws its bars (engine-view/workstation.ts).
import { z } from 'zod';

export const MUSIC_SCORES = {
  gentle: [60, 64, 67, 64, 62, 65, 69, 65],
  bright: [60, 67, 72, 69, 65, 69, 72, 67],
} as const;

const programSchema = z.strictObject({
  score: z.enum(['gentle', 'bright']),
  period: z.number().min(0.25).max(2),
  task: z.string().min(1),
});
/** A typed optional workstation program; labels alone never create behavior. */
export function recordedMusicProgram(
  config: Record<string, string | number | boolean> | undefined,
) {
  if (
    !config ||
    config.programKind !== 'electronic-music/v1' ||
    typeof config.programData !== 'string' ||
    typeof config.programAction !== 'string'
  )
    return undefined;
  try {
    const parsed = programSchema.safeParse(JSON.parse(config.programData));
    return parsed.success ? parsed.data : undefined;
  } catch {
    return undefined;
  }
}
