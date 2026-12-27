// What can be chosen for a chat: the mode and the model. Used by a new chat and by a running one.
import { Eye, LockOpen, SquareCheckBig } from '../ui/icons.js'
import { computed } from 'vue'
import { isOutside } from '../models/address.js'
import { choices } from '../models/choices.js'
import { state } from '../store.js'
import { t } from './texts.js'

export const modes = computed(() => [
  { value: 'look', label: t('look'), about: t('lookAbout'), icon: Eye },
  { value: 'ask', label: t('ask'), about: t('askAbout'), icon: SquareCheckBig },
  { value: 'all', label: t('all'), about: t('allAbout'), icon: LockOpen, tone: 'warning' },
])

/** A server and a model as one value for a list. */
export const joined = (server, model) => JSON.stringify([server, model ?? ''])

const hostOf = (address) => (URL.canParse(address) ? new URL(address).host : address)

/** Whether the person has removed the server of this chat. The engine sends nothing there any more. */
export const hasLostServer = (card) => !card.guest && Boolean(state.settings.values.removed?.includes(card.server.replace(/\/+$/, '')))

/** Every model of the saved servers. `now` is [server, model] of the chat, which may no longer be among them. */
export function modelsWith(now) {
  const all = choices().flatMap(({ address, models }) => (models.length ? models : ['']).map((model) => [address, model]))
  if (now[0] && !all.some(([server, model]) => server === now[0] && model === now[1])) all.unshift(now)
  return all.map(([server, model]) => ({
    value: joined(server, model),
    label: model || hostOf(server),
    about: isOutside(server) ? t('serverOutside', { server }) : server,
  }))
}
