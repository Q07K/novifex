// Which notices are shown, and how.

/**
 * A server that is gone can cause the same message many times. It is shown once, with how often it came. Each button does
 * something of its own, for example it brings back one of two chats with the same name, so those stay apart.
 */
export function grouped(notices) {
  const found = new Map()
  for (const { id, text, kind, act } of notices) {
    const key = act ? id : text
    found.set(key, { key, text, kind, act, ids: [...(found.get(key)?.ids ?? []), id] })
  }
  return [...found.values()]
}

/** The newest two, and every button: it may be the only way back, and only for a short time. */
export const shownOf = (groups) => groups.filter(({ act }, place) => act || place >= groups.length - 2)
