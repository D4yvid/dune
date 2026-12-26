/** A node that ran the join command and waits for the owner to let it in. */
export type PendingNode = {
  id: string;
  hostname: string;
  os: string;
  arch: string;
  address: string;
};

/** What the SSH-only form asks for. */
export type SshConnection = {
  name: string;
  host: string;
  port: number;
  user: string;
  auth: 'key' | 'password';
  privateKey: string;
  publicKey: string;
  password: string;
};

export type MachineJoinAdapter = {
  /** The one-line join command for a platform, with a fresh one-time token. */
  command(platform: 'unix' | 'windows'): string;
  /** Calls back when a node dials in with the current token. */
  watch(onnode: (node: PendingNode) => void): () => void;
  approve(id: string): void;
  /** Tries the connection from the main node; an error in words, or null. */
  test(connection: SshConnection): Promise<string | null>;
  addSsh(connection: SshConnection): void;
};

const TOKEN = 'dj_7Kq2xM9vT4';
const ARRIVES = 6000;

/** Joining machines, simulated in the browser until the daemon has `machine.join.*`. */
export function localMachineJoin(): MachineJoinAdapter {
  return {
    command: (platform) =>
      platform === 'unix'
        ? `curl -fsSL https://dune.local/join | sh -s -- --token ${TOKEN}`
        : `iwr https://dune.local/join.ps1 -UseBasicParsing | iex; Join-Dune -Token ${TOKEN}`,
    watch(onnode) {
      const timer = setTimeout(
        () =>
          onnode({
            id: 'node-new',
            hostname: 'mac-studio',
            os: 'macOS 15.2',
            arch: 'aarch64',
            address: '192.168.18.23',
          }),
        ARRIVES,
      );

      return () => clearTimeout(timer);
    },
    approve: () => undefined,
    test: (c) =>
      Promise.resolve(
        c.host.trim() === ''
          ? 'Give the host.'
          : c.auth === 'key' && c.privateKey === ''
            ? 'Pick the private key.'
            : null,
      ),
    addSsh: () => undefined,
  };
}
