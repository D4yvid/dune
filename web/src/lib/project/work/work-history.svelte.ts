/**
 * The work items opened in this tab, in order, like a browser's history: opening an item from a link
 * drops what was ahead and adds it; back and forward walk the list.
 */
let trail = $state<string[]>([]);
let at = $state(-1);

export const workHistory = {
  /** Records an opened item, unless back or forward landed on it. */
  visit(id: string) {
    if (trail[at] === id) return;

    trail = [...trail.slice(0, at + 1), id];
    at = trail.length - 1;
  },
  get back(): string | undefined {
    return trail[at - 1];
  },
  get forward(): string | undefined {
    return trail[at + 1];
  },
  /** Moves the cursor one step and returns the item there. */
  step(by: -1 | 1): string | undefined {
    const next = trail[at + by];

    if (next !== undefined) at += by;

    return next;
  },
};
