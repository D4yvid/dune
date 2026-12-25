const HOME = new Set(['/(app)', '/(app)/new-chat', '/(app)/inbox', '/(app)/c/[id]']);

/** Which rail entry a route belongs to: 'home', 'settings', 'new', a project id, or null. */
export function railActive(
  routeId: string | null,
  params: Record<string, string | undefined>,
): string | null {
  if (routeId === null) return null;

  if (HOME.has(routeId)) return 'home';

  if (routeId.startsWith('/(app)/settings')) return 'settings';

  if (routeId.startsWith('/(app)/p/[project]')) return params.project ?? null;

  return routeId === '/(app)/new' ? 'new' : null;
}
