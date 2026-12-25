import { workspace } from '#lib/adapters/index.ts';

// A known project's first level is its sidebar on phones; an unknown one pushes its "not found".
export const load = ({ params }: { params: { project: string } }) => ({
  pushed: workspace.project(params.project) === null,
  project: params.project,
});
