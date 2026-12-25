export const load = ({ params }: { params: { project: string; thread: string } }) => ({
  pushed: true,
  project: params.project,
  thread: params.thread,
});
