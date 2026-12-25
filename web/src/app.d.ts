// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
  namespace App {
    /** Shallow history entries: an open drawer, so the back gesture closes it. */
    interface PageState {
      drawer?: boolean;
    }
  }
}

export {};
