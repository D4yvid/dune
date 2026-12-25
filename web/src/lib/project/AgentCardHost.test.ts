import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import AgentCardHost from './AgentCardHost.svelte';

test("a click on an agent's chip or marked name opens its card; other chips do not", async () => {
  document.body.insertAdjacentHTML(
    'beforeend',
    '<span data-token=\'{!@agent(name: "Tony")!}\'>Tony</span><span data-token="@work:CLUB-28">CLUB-28</span><span data-agent-card="Mark">Mark</span>',
  );

  render(AgentCardHost, { projectId: 'club-device' });

  await userEvent.click(screen.getByText('CLUB-28'));
  expect(screen.queryByText('Open session')).toBeNull();

  await userEvent.click(screen.getByText('Tony'));
  // jsdom cannot measure the anchor, so the card is laid out but not counted as visible: query its text.
  expect((await screen.findByText('Open session')).closest('a')).toHaveAttribute(
    'href',
    '/p/club-device/a/Tony',
  );

  expect(screen.getByText('Latest')).toBeInTheDocument();

  await userEvent.click(screen.getByText('Mark'));
  expect(await screen.findByText('developer')).toBeInTheDocument();
});

test('a second resting on an agent chip opens its card without a click', async () => {
  document.body.insertAdjacentHTML(
    'beforeend',
    `<span data-token='{!@agent(name: "Leo")!}'>Leo chip</span>`,
  );

  render(AgentCardHost, { projectId: 'club-device' });

  await userEvent.hover(screen.getByText('Leo chip'));
  expect(await screen.findByText('Open session', {}, { timeout: 2000 })).toBeInTheDocument();
});

test('a second resting on any other chip opens its preview', async () => {
  document.body.insertAdjacentHTML(
    'beforeend',
    `<span data-token='{!@work-item(id: "CLUB-28")!}'>CLUB-28 chip</span>`,
  );

  render(AgentCardHost, { projectId: 'club-device' });

  await userEvent.hover(screen.getByText('CLUB-28 chip'));
  expect(await screen.findByText('Open', { exact: false }, { timeout: 2000 })).toBeInTheDocument();
});
