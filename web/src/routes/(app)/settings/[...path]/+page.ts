export const load = ({ params }: { params: { path: string } }) => ({
  pushed: true,
  path: params.path,
});
