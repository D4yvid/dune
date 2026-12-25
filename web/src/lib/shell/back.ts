/**
 * Where back goes from a pushed level. With in-app history it is the
 * browser's back; landing straight on a pushed URL (a link, a new tab, a PWA
 * launch) there is nothing behind it, so back opens the parent level instead.
 */
export function backTarget(hasHistory: boolean, routeId: string | null): 'history' | string {
  if (hasHistory) return 'history';

  return routeId?.startsWith('/(app)/settings/') ? '/settings' : '/';
}
