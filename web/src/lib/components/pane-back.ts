import { getContext, setContext } from 'svelte';

const KEY = Symbol('pane-back');

/**
 * A phone's pushed level: its header shows a back button that leaves the level, slide and all, and,
 * when the page has a side column, a menu button that opens it as a drawer.
 */
export type PaneBack = {
  readonly show: boolean;
  back: () => void;
  readonly drawer: boolean;
  openDrawer: () => void;
};

export const providePaneBack = (back: PaneBack) => setContext(KEY, back);

export const paneBack = (): PaneBack | undefined => getContext<PaneBack | undefined>(KEY);
