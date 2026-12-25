// Phones show the settings' tree as their first level; wide screens open General.
export const load = ({ params }: { params: { project: string } }) => ({
  pushed: false,
  project: params.project,
});
