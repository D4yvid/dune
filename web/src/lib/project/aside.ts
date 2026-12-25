export type Aside =
  'people' | 'files' | 'worktrees' | 'view-options' | 'doc-info' | 'machine' | 'work-item';

/** What the right column shows on a project route: it follows the page, or nothing. */
export function asideFor(
  routeId: string | null,
  params: Record<string, string | undefined>,
): Aside | null {
  if (routeId === '/(app)/p/[project]/c/[thread]' || routeId === '/(app)/p/[project]/a/[agent]')
    return 'people';

  if (routeId === '/(app)/p/[project]/v/[view]') return 'view-options';

  if (routeId === '/(app)/p/[project]/d/[doc]') return 'doc-info';

  if (routeId === '/(app)/p/[project]/w/[item]') return 'work-item';

  if (routeId !== '/(app)/p/[project]/t/[tool]') return null;

  const byTool: Record<string, Aside> = {
    source: 'files',
    worktrees: 'worktrees',
    'state-machines': 'machine',
  };

  return byTool[params.tool ?? ''] ?? null;
}
