/** Peak above which a stream counts as carrying sound. */
const SOUND_PEAK = 0.01;

export const carriesSound = (peak: number) => peak > SOUND_PEAK;

/** A peak (0 to 1, more when it clips) on a meter. */
export const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);
