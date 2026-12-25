export const load = ({ params }: { params: { project: string; tool: string } }) => ({
  pushed: true,
  project: params.project,
  tool: params.tool,
});
