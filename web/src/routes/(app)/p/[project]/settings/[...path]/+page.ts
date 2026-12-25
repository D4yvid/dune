export const load = ({ params }: { params: { project: string; path: string } }) => ({
  pushed: true,
  project: params.project,
  path: params.path,
});
