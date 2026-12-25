import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

const view = async (threadId = 'club-wa-login') => {
  const { default: ChannelView } = await import('./ChannelView.svelte');

  return render(ChannelView, { projectId: 'club-device', threadId });
};

test('shows the six v9 messages with tool lines, the seen line and the approval card', async () => {
  await view();

  expect(screen.getAllByRole('article')).toHaveLength(7);
  expect(screen.getByText(/session tokens stored on disk/)).toBeInTheDocument();
  expect(screen.getByText(/a.b.c → LoginManager/)).toBeInTheDocument();
  expect(
    screen.getByText('seen by CEO · CTO · Tony · Saul · Mark', { exact: false }),
  ).toBeInTheDocument();

  expect(screen.getByRole('region', { name: 'plan v2: WA login flow' })).toBeInTheDocument();
});

test('thread header shows agents › WA login flow', async () => {
  await view();
  const heading = screen.getByRole('heading', { level: 1 });

  expect(heading).toHaveTextContent('agents › WA login flow');
  expect(heading.parentElement).toHaveTextContent('thread · 9 members · live');
});

test('Approve marks the card approved and clears the inbox item', async () => {
  const { workspace } = await import('../adapters/index.ts');
  await view();

  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));

  expect(await screen.findByText('Approved')).toBeInTheDocument();
  expect(workspace.inbox().some((i) => i.message_id === 'club-m6')).toBe(false);
});

test('Open goes to the plan doc', async () => {
  await view();

  await userEvent.click(screen.getByRole('button', { name: 'Open' }));

  expect(goto).toHaveBeenCalledWith('/p/club-device/d/plan-v2');
});

test('Comment prefills the composer', async () => {
  await view();

  await userEvent.click(screen.getByRole('button', { name: 'Comment' }));

  await vi.waitFor(() => expect(screen.getByRole('textbox', { name: 'Message' })).toHaveFocus());
  expect(screen.getByRole('textbox', { name: 'Message' })).toHaveTextContent(
    'Re: plan v2: WA login flow —',
  );
});

test('sending posts an owner message that appears in the feed', async () => {
  await view();

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'ship it{Enter}');

  expect(await screen.findByText('ship it')).toBeInTheDocument();
  expect(screen.getByText('You')).toBeInTheDocument();
});

test('the placeholder names the channel and phones get the people button', async () => {
  const { viewport } = await import('#lib/shell/viewport.svelte.ts');
  const spy = vi.spyOn(viewport, 'narrow', 'get').mockReturnValue(true);
  await view('club-agents');

  expect(screen.getByRole('textbox', { name: 'Message' })).toHaveAttribute(
    'aria-placeholder',
    'Message # agents · @mention to steer',
  );

  expect(screen.getByRole('link', { name: 'Team and machines' })).toHaveAttribute(
    'href',
    '/p/club-device/people',
  );

  spy.mockRestore();
});

test('unknown thread shows not found', async () => {
  await view('nope');

  expect(screen.getByRole('heading', { name: 'Channel not found' })).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Back to club-device' })).toHaveAttribute(
    'href',
    '/p/club-device',
  );
});

test('approving does not jump the feed to the bottom', async () => {
  const { container } = await view();
  const feed = container.querySelector('.feed');

  if (!feed) throw new Error('missing feed');

  await vi.waitFor(() => expect(feed.scrollTop).toBe(feed.scrollHeight));
  Object.defineProperty(feed, 'scrollHeight', { configurable: true, value: 900 });
  feed.scrollTop = 100;

  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));
  await screen.findByText('Approved');
  await new Promise((resolve) => setTimeout(resolve, 0));

  expect(feed.scrollTop).toBe(100);
});

test("authors are coloured by their team: Tony's devs are blue, Pearl's leads purple", async () => {
  await view();

  expect(screen.getAllByText('Tony', { selector: '.who' })[0]).toHaveAttribute('data-hue', 'blue');
  expect(screen.getAllByText('Pearl', { selector: '.who' })[0]).toHaveAttribute(
    'data-hue',
    'purple',
  );
});

test('the Chat is with the orchestrator and links the channels it names', async () => {
  await view('club-chat');

  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Chat');
  expect(screen.getByText('chat with Pearl · orchestrator')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'agents' })).toHaveAttribute(
    'href',
    '/p/club-device/c/club-agents',
  );

  expect(screen.getByRole('textbox', { name: 'Message' })).toHaveAttribute(
    'aria-placeholder',
    'Message Pearl · @mention to steer',
  );
});
