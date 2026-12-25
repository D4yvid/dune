const KEY = 'dune.sidebar.folded';

const read = (): Record<string, boolean> => {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}');

    return typeof saved === 'object' && saved !== null ? (saved as Record<string, boolean>) : {};
  } catch {
    return {};
  }
};

let folded = $state<Record<string, boolean>>(typeof localStorage === 'undefined' ? {} : read());

/** Which sidebar sections the owner folded, kept across visits; every section starts open. */
export const sidebarFolds = {
  isOpen: (section: string) => !folded[section],
  set(section: string, open: boolean) {
    folded = { ...folded, [section]: !open };

    try {
      localStorage.setItem(KEY, JSON.stringify(folded));
    } catch {
      // Storage full or blocked: the fold still holds for this visit.
    }
  },
};
