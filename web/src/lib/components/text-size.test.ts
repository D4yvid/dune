import { render } from '@testing-library/svelte';
import { describe, expect, test } from 'vitest';
import Badge from './Badge.svelte';
import Button from './Button.svelte';
import Card from './Card.svelte';
import Mention from './Mention.svelte';
import SectionHeader from './SectionHeader.svelte';
import SidebarItem from './SidebarItem.svelte';
import StatBar from './StatBar.svelte';
import { text } from './test-snippets';
import type { TextSize } from './text-size';
import ToolLine from './ToolLine.svelte';

type Mount = (size?: TextSize) => { container: HTMLElement };

const DEFAULTS: Record<string, TextSize> = {
  SectionHeader: 'small',
  SidebarItem: 'small',
  ToolLine: 'small',
};

const cases: [string, Mount][] = [
  ['Badge', (size) => render(Badge, { size, children: text('3') })],
  ['Button', (size) => render(Button, { size, children: text('Open') })],
  ['Card', (size) => render(Card, { size, children: text('Plan') })],
  ['Mention', (size) => render(Mention, { size, agent: 'Tony' })],
  ['SectionHeader', (size) => render(SectionHeader, { size, children: text('DOCS') })],
  ['SidebarItem', (size) => render(SidebarItem, { size, onclick: () => {}, children: text('a') })],
  ['StatBar', (size) => render(StatBar, { size, value: 50, tone: 'cpu' })],
  ['ToolLine', (size) => render(ToolLine, { size, name: 'run', summary: 'b', status: 'done' })],
];

describe.each(cases)('%s text size', (name, mount) => {
  test('uses its default size unless told otherwise', () => {
    const { container } = mount();
    const expected = DEFAULTS[name] ?? 'default';

    expect(container.querySelector('[data-text]')).toHaveAttribute('data-text', expected);
  });

  test.each(['default', 'small', 'tiny'] as const)('takes the %s size', (size) => {
    const { container } = mount(size);

    expect(container.querySelector('[data-text]')).toHaveAttribute('data-text', size);
  });
});
