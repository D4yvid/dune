import { readFileSync } from 'node:fs';
import { render, screen } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import Page from './+page.svelte';

test('kit page has a heading and the foundation sections', () => {
  render(Page);

  expect(screen.getByRole('heading', { level: 1, name: /kit/ })).toBeInTheDocument();
  for (const title of [
    'Logo',
    'Type',
    'Icon',
    'Button',
    'Badge',
    'Card',
    'StatusSquare',
    'Avatar',
    'QuickTile',
    'Composer',
    'RichText',
    'ChatMessage',
    'MessageParts',
    'ApprovalCard',
    'InboxCard',
    'Team and machines',
    'LimitRow',
    'Checkbox',
    'Toggle',
    'Slider',
    'SettingRow',
    'SettingsTree',
    'SettingsIndex',
    'SettingsBody',
    'FilePicker',
    'SettingsSection',
    'SettingsHeader',
    'SettingsEntityList',
    'RadioGroup',
    'Select',
    'EntitySelect',
    'SearchInput',
    'DateTimePicker',
    'PixelClock',
    'AgentPopover',
    'AgentProfile',
    'Composer with @',
    'PaneHeader',
  ]) {
    expect(screen.getByRole('region', { name: title })).toBeInTheDocument();
  }
});

test('type specimen shows every face at every size, italic included', () => {
  render(Page);
  const type = screen.getByRole('region', { name: 'Type' });

  for (const size of ['16.5px', '14px', '11px']) {
    for (const face of ['regular', 'bold', 'italic']) {
      expect(type.querySelector(`[data-size="${size}"][data-face="${face}"]`)).not.toBeNull();
    }
  }
});

test('the sticky header stacks above positioned content scrolling under it', () => {
  const source = readFileSync('src/routes/__design_kit/+page.svelte', 'utf8');
  const header = source.match(/position: sticky;[^}]*\}/)?.[0] ?? '';

  expect(header).toMatch(/z-index: [1-9]/);
});
