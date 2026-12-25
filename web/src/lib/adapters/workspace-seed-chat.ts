import type { Message } from '../proto/Message.ts';
import type { Thread } from '../proto/Thread.ts';
import { at, mention, message, text } from './workspace-seed.ts';

/** Each project's Chat: the owner's prompts to the orchestrator, who fans the work out to the channels. */

const chat = (projectId: string, prefix: string): Thread => ({
  id: `${prefix}-chat`,
  project_id: projectId,
  title: 'Chat',
  kind: 'direct',
  parent: null,
  participants: ['Pearl'],
});

export const chatThreads: Thread[] = [
  chat('club-device', 'club'),
  chat('dune', 'dune'),
  chat('infra', 'infra'),
];

export const chatMessages: Message[] = [
  message('club-c1', 'club-chat', 'owner', at(16, 18), [
    text('Users should log in to WhatsApp once and stay linked. Plan it.'),
  ]),
  message('club-c2', 'club-chat', 'Pearl', at(16, 20), [
    text('On it. Opened WA login flow in #agents and asked '),
    mention('CEO'),
    text(', '),
    mention('CTO'),
    text(' and '),
    mention('Tony'),
    text(' to weigh in. The plan comes back here for you.'),
  ]),
];
