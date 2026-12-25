export const load = ({ params }: { params: { project: string; doc: string } }) => ({
  pushed: true,
  project: params.project,
  doc: params.doc,
});
