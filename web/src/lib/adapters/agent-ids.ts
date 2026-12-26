/**
 * An agent's id: it never changes, so a mention keeps pointing at the agent through renames.
 * Locally it comes from the seed's name; the daemon will hand out its own.
 */
export const agentId = (seedName: string) => `ag_${seedName.toLowerCase()}`;
