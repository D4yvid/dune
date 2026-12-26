const KEY = 'dune.debug';

const read = () => {
  try {
    return localStorage.getItem(KEY) === 'viewport';
  } catch {
    return false;
  }
};

/** The viewport debugging overlay, switched from Settings › About and kept on this device. */
export const viewportDebug = $state({ on: typeof localStorage === 'undefined' ? false : read() });

export function setViewportDebug(on: boolean): void {
  viewportDebug.on = on;

  try {
    if (on) localStorage.setItem(KEY, 'viewport');
    else localStorage.removeItem(KEY);
  } catch {
    // Storage refused: the switch still holds for this visit.
  }
}
