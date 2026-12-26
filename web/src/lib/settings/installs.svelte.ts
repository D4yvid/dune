/** An install or a removal under way, by package id: how far it has come. */
export type Job = { value: number; removing: boolean; done?: boolean };

const jobs = $state<Record<string, Job>>({});
const TICK = 120;
/** How long a finished job flashes (green in, red out) before it clears. */
const FLASH = 1000;

/** The job under way for `id`, or null. */
export const jobOf = (id: string): Job | null => jobs[id] ?? null;

/**
 * Starts installing (or removing) `id` and moves its progress until it is done; simulated in the
 * browser until the daemon streams install progress.
 */
export function runJob(id: string, removing: boolean, random: () => number = Math.random): void {
  jobs[id] = { value: 0, removing };

  const timer = setInterval(() => {
    const job = jobs[id];

    if (!job || job.removing !== removing || job.done) {
      clearInterval(timer);

      return;
    }

    const value = Math.min(1, job.value + (removing ? 0.12 : 0.04) + random() * 0.1);

    if (value >= 1) {
      clearInterval(timer);
      jobs[id] = { value: 1, removing, done: true };
      setTimeout(() => {
        if (jobs[id]?.done && jobs[id]?.removing === removing) delete jobs[id];
      }, FLASH);

      return;
    }

    jobs[id] = { value, removing };
  }, TICK);
}
