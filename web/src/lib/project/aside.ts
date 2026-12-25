export type Aside = 'people' | 'files' | 'worktrees' | 'view-options' | 'doc-info';

/** What the right column shows on a project route: it follows the page, or nothing. */
export function asideFor(
  routeId: string | null,
  params: Record<string, string | undefined>,
): Aside | null {
  if (routeId === '/(app)/p/[project]/c/[thread]') return 'people';

  if (routeId === '/(app)/p/[project]/v/[view]') return 'view-options';

  if (routeId === '/(app)/p/[project]/d/[doc]') return 'doc-info';

  if (routeId !== '/(app)/p/[project]/t/[tool]') return null;

  const byTool: Record<string, Aside> = { source: 'files', worktrees: 'worktrees' };

  return byTool[params.tool ?? ''] ?? null;
}
