export const load = ({ params }: { params: { project: string } }) => ({
  pushed: true,
  project: params.project,
});
