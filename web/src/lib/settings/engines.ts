/** The models each engine offers, best first. */
const MODELS: Record<string, string[]> = {
  'claude-code': ['opus', 'sonnet', 'haiku'],
  codex: ['gpt', 'gpt-mini'],
  antigravity: ['gemini-pro', 'gemini-flash'],
};

/** The catalog id of an agent's engine as the workspace names it (`claude` → `claude-code`). */
export function engineId(engine: string): string {
  const byName: Record<string, string> = {
    claude: 'claude-code',
    gpt: 'codex',
    gemini: 'antigravity',
  };

  return byName[engine] ?? engine;
}

/** The models an engine offers; none for an engine the catalog does not know. */
export const modelsOf = (engine: string): string[] => MODELS[engineId(engine)] ?? [];
