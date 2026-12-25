import { goto } from '$app/navigation';
import { page } from '$app/state';

/** The open machine (`?m=`) and the lit state (`?s=`) live in the URL, shared by the page and its side column. */
export const machineParams = () => ({
  machine: page.url.searchParams.get('m') ?? '',
  state: page.url.searchParams.get('s') ?? '',
});

export function setMachineParams(next: { machine?: string; state?: string }): void {
  const url = new URL(page.url.href);

  for (const [key, value] of [
    ['m', next.machine],
    ['s', next.state],
  ] as const) {
    if (value === undefined) continue;

    if (value) url.searchParams.set(key, value);
    else url.searchParams.delete(key);
  }

  void goto(url, { replace: true });
}
