export const load = ({ params }: { params: { project: string; agent: string } }) => ({
  pushed: true,
  project: params.project,
  agent: params.agent,
});
