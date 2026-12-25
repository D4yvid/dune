import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto }));

beforeEach(() => {
  localStorage.clear();
  goto.mockClear();
});

afterEach(() => vi.useRealTimers());

test('Home shows the three tiles and Ask anything', async () => {
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  expect(screen.getByRole('link', { name: /New project/ })).toHaveAttribute('href', '/new');
  expect(screen.getByRole('link', { name: /Open existing/ })).toHaveAttribute('href', '/open');
  expect(screen.getByRole('link', { name: /Clone repository/ })).toHaveAttribute('href', '/clone');
  expect(screen.getByRole('textbox', { name: 'Message' })).toHaveAttribute(
    'aria-placeholder',
    'Ask anything…',
  );
});

test('sending from Home creates a conversation and opens it', async () => {
  const { conversations } = await import('#lib/adapters/index.ts');
  const before = conversations.list().length;
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'Explain flakes{Enter}');

  const list = conversations.list();
  expect(list).toHaveLength(before + 1);
  expect(list[0]?.title).toBe('Explain flakes');
  expect(goto).toHaveBeenCalledWith(`/c/${list[0]?.id}`);
});

test('a second Enter while starting does not create two conversations', async () => {
  goto.mockImplementation(() => new Promise(() => {}));
  const { conversations } = await import('#lib/adapters/index.ts');
  const before = conversations.list().length;
  const { default: Page } = await import('./+page.svelte');
  render(Page);
  const field = screen.getByRole('textbox', { name: 'Message' });

  await userEvent.type(field, 'one{Enter}');
  await userEvent.type(field, 'two{Enter}');

  expect(conversations.list()).toHaveLength(before + 1);
  goto.mockReset();
});

test('a conversation shows its messages and the agent reply arrives', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { conversations } = await import('#lib/adapters/index.ts');
  const chat = conversations.create('codex', 'Greetings');
  const { default: Page } = await import('./c/[id]/+page.svelte');
  render(Page, { data: { id: chat.id } });

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'hello{Enter}');
  expect(screen.getByText('hello')).toBeInTheDocument();
  await vi.advanceTimersByTimeAsync(700);

  expect(await screen.findByText(/simulated reply/)).toBeInTheDocument();
  expect(screen.getAllByText('Orchestrator').length).toBeGreaterThan(0);
});

test('an unknown conversation shows not found with a way Home', async () => {
  const { default: Page } = await import('./c/[id]/+page.svelte');
  render(Page, { data: { id: 'nope' } });

  expect(screen.getByText('Conversation not found')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Back to Home' })).toHaveAttribute('href', '/');
});

test('starting from New chat replaces it, so back goes to the sidebar', async () => {
  goto.mockResolvedValue(undefined);
  const { default: Page } = await import('./new-chat/+page.svelte');
  render(Page);

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'From new chat{Enter}');

  expect(goto).toHaveBeenCalledWith(expect.stringMatching(/^\/c\//), { replaceState: true });
});

test('switching conversations clears the draft', async () => {
  const { conversations } = await import('#lib/adapters/index.ts');
  const a = conversations.create('codex', 'Alpha');
  const b = conversations.create('codex', 'Beta');
  const { default: Page } = await import('./c/[id]/+page.svelte');
  const view = render(Page, { data: { id: a.id } });

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'draft for A');
  await view.rerender({ data: { id: b.id } });

  expect(screen.getByRole('textbox', { name: 'Message' })).toHaveTextContent('');
});

test('while a start is opening, Send shows busy', async () => {
  goto.mockImplementation(() => new Promise(() => {}));
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'one{Enter}two');

  expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
  goto.mockReset();
});

test('with no agents installed, the orchestrator runs on Claude Code', async () => {
  const { conversations } = await import('#lib/adapters/index.ts');
  const { default: Page } = await import('./+page.svelte');
  render(Page);

  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'hi{Enter}');
  expect(conversations.list()[0]?.agent).toBe('claude-code');
});

test('Home to conversation to reply, end to end', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  goto.mockResolvedValue(undefined);
  const { default: Home } = await import('./+page.svelte');
  const home = render(Home);
  await userEvent.type(screen.getByRole('textbox', { name: 'Message' }), 'Explain flakes{Enter}');
  const path = String(goto.mock.calls.at(-1)?.[0]);
  home.unmount();

  const { default: Chat } = await import('./c/[id]/+page.svelte');
  render(Chat, { data: { id: path.replace('/c/', '') } });
  await vi.advanceTimersByTimeAsync(700);

  expect(screen.getByText('Explain flakes', { selector: '.text .body' })).toBeInTheDocument();
  expect(await screen.findByText(/simulated reply/)).toBeInTheDocument();
});
