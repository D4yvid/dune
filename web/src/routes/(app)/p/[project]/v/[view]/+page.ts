export const load = ({ params }: { params: { project: string; view: string } }) => ({
  pushed: true,
  project: params.project,
  view: params.view,
});
