export const load = ({ params }: { params: { project: string; item: string } }) => ({
  pushed: true,
  project: params.project,
  item: params.item,
});
