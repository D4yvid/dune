import type { DocEntry } from './workspace.ts';

/** club-device's state machines, as docs in the `machines` folder (invented). */

const SRC = 'app/src/main/java/club';

const adbBridge = `# AdbBridge.state

The connection to the adb server on the host.

- type: BridgeState
- source: ${SRC}/device/adb/BridgeState.kt:3
- initial: offline

## States

- offline: no socket open
- connecting: the handshake is on its way
- online: commands go through

## Transitions

- offline -> connecting: on connect
- connecting -> online: on handshake
- connecting -> offline: after 10s
- online -> offline: on disconnect
`;

const deviceLogin = `# DeviceLogin.link

Links the device to a WhatsApp account with a pairing code. It needs the
adb bridge up, and while it is linked it runs the outbox.

- type: LinkState
- source: ${SRC}/device/login/DeviceLogin.kt:3
- initial: idle

## States

- idle: not linked, nothing running
- linking: waiting for the code typed on the phone
- linked [runs Outbox.state]: the session is live
- expired: the code or the session ran out

## Transitions

- idle -> linking: on start, when AdbBridge.state is online
- linking -> linked: on code
- linking -> idle: on cancel
- linking -> expired: after 60s
- linked -> expired: on session-end
- expired -> linking: on start, when AdbBridge.state is online
- * -> idle: on AdbBridge.state -> offline
`;

const outbox = `# Outbox.state

Sends queued messages while the device is linked.

- type: OutboxState
- source: ${SRC}/chat/Outbox.kt:3
- initial: paused

## States

- paused: the device is not linked
- draining: sending the queue, oldest first
- idle: the queue is empty

## Transitions

- paused -> draining: on DeviceLogin.link -> linked
- draining -> idle: on empty
- idle -> draining: on enqueue
- draining -> paused: on DeviceLogin.link -> expired
- idle -> paused: on DeviceLogin.link -> expired
`;

const whatsappMessage = `# WhatsappMessage.status

One outgoing message, from the queue to the contact reading it.

- type: StatusState
- source: ${SRC}/chat/WhatsappMessage.kt:3
- initial: pending

## States

- pending: queued on the device
- inflight: handed to WhatsApp
- sent: the server has it
- delivered: the contact's phone has it
- read [final]: the contact opened it
- failed [failure]: gave up

## Transitions

- pending -> inflight: on send, when Outbox.state is draining
- pending -> failed: after 24h
- inflight -> sent: on ack(server)
- inflight -> delivered: on ack(device)
- inflight -> read: on ack(read)
- inflight -> failed: on error
- sent -> delivered: on ack(device)
- sent -> read: on ack(read)
- sent -> failed: on error
- delivered -> read: on ack(read)
`;

const doc = (id: string, title: string, markdown: string): DocEntry => ({
  id,
  projectId: 'club-device',
  title,
  icon: 'algorithm',
  markdown,
  approval: null,
  folder: 'machines',
  kind: 'machine',
});

export const clubMachineDocs: DocEntry[] = [
  doc('machine-whatsapp-message', 'WhatsappMessage.status', whatsappMessage),
  doc('machine-outbox', 'Outbox.state', outbox),
  doc('machine-device-login', 'DeviceLogin.link', deviceLogin),
  doc('machine-adb-bridge', 'AdbBridge.state', adbBridge),
];
