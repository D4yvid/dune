type Query = {
  matches: boolean;
  addEventListener(type: 'change', listener: (event: { matches: boolean }) => void): void;
  removeEventListener(type: 'change', listener: (event: { matches: boolean }) => void): void;
};

/** The phone layout (Discord-style levels) below this width. */
export const NARROW_QUERY = '(max-width: 720px)';

/** Tracks a media query; `narrow` is false where there is no matchMedia. */
export function createViewport(open: () => Query | null) {
  const query = open();
  let narrow = $state(query?.matches ?? false);

  query?.addEventListener('change', (event) => {
    narrow = event.matches;
  });

  return {
    get narrow() {
      return narrow;
    },
  };
}

export const viewport = createViewport(() =>
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? window.matchMedia(NARROW_QUERY)
    : null,
);
