export const load = ({ params }: { params: { section: string } }) => ({
  pushed: true,
  section: params.section,
});
