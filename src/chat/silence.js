/** After this many ms the person should know that nothing arrives. */
const LONG = 60_000

/** What a model writes into a call does not reach the screen, so while it makes one nobody can say that nothing arrives. */
export const isSilent = (state, draft, ms) => ms >= LONG && (state === 'reading' || state === 'writing') && !draft.tools.length
