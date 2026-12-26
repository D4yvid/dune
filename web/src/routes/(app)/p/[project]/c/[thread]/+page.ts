/** `?message=ID` opens the channel on that message, centred and marked. */
export const load = ({
  params,
  url,
}: {
  params: { project: string; thread: string };
  url: URL;
}) => ({
  pushed: true,
  project: params.project,
  thread: params.thread,
  message: url.searchParams.get('message'),
});
