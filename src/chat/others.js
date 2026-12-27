import { keyOf } from '../layout/same.js'

/** Chats of the same computer and port take turns, however the address is written. The engine sees it like this, too. */
const turnsAt = (address) => address.trim().toLowerCase().split('://').at(-1).split('/')[0].replace(/^(localhost|\[::1\])/, '127.0.0.1')

/** The chat that has the turn at the model server while `card` waits in line. Nobody knows it if a check of a model has it. */
export function aheadOf(card, cards) {
  const same = cards.filter(({ id, guest, server }) => id !== card.id && !guest && turnsAt(server) === turnsAt(card.server))
  // While one tries again, others get their turn. What another program does with its turn is not known here.
  return ['writing', 'reading', 'retrying', 'elsewhere'].map((state) => same.find((other) => other.state === state)).find(Boolean)
}

/** Of these chats, those that may change files in this folder: they work in it, in one above it or in one inside it. */
export function othersIn(folder, cards) {
  const here = keyOf(folder, '')
  return cards.filter((card) => {
    const there = keyOf(card.folder, '')
    return !['side', 'agent', 'test'].includes(card.kind) && (here.startsWith(there) || there.startsWith(here))
  })
}
