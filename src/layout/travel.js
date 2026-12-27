// Tabs that go to another window, one or several together. They leave this window only after the other one has said that it has them.
import { on } from '../engine.js'
import { newWindow, passOn } from '../host.js'
import { attempt, notice } from '../store.js'
import { words } from '../words.js'
import { bring, fine, layout, open, remove, seen, tabOf, used } from './layout.js'
import { same } from './same.js'

const t = words({
  en: { lost: 'The other window did not answer, so the tab stays here.', unsaved: 'Something in this tab is not saved yet. Save or cancel it first. Then the tab can go to another window.' },
  ko: { lost: '다른 창이 답하지 않아서 탭을 여기에 두었습니다.', unsaved: '이 탭에 아직 저장하지 않은 것이 있습니다. 먼저 저장하거나 취소하면 다른 창으로 옮길 수 있습니다.' },
})

/** What to do when tabs have arrived, by the key of their message. */
const underway = new Map()
/** Keys of the messages with tabs that came here. One can come twice. */
const arrived = new Set()
const gone = new Set()
on('window_gone', (label) => gone.add(label))
/** Two tabs can show the same page, so the very one comes first. */
const idOf = (at) => (layout.tabs.find((tab) => tab.at === at) ?? layout.tabs.find((tab) => same(tab.at, at)))?.id

/** Whether something in these tabs would be lost on the way. Then all of them stay, and the person hears why. */
function refused(ids) {
  const unsaved = () => ids.some((id) => tabOf(id)?.unsaved)
  if (unsaved()) notice(t('unsaved'), 'question', { until: () => !unsaved() })
  return unsaved()
}

/** Gives what `all` tabs show to another window, in this order. `spot` is {x, y} in that window, and number `held` is in front there. */
export async function give(label, all, spot = {}, held = 0) {
  const ids = all.map(idOf)
  if (refused(ids)) return
  const key = crypto.randomUUID()
  let there = false
  underway.set(key, () => {
    there = true
    remove(ids)
  })
  // A new window hears nothing until its page has loaded.
  for (let tries = 0; !there && !gone.has(label) && tries < 60; tries++) {
    await passOn(label, { take: { key, all, held, ...spot } }).catch(() => {})
    await new Promise((done) => setTimeout(done, 150))
  }
  underway.delete(key)
  if (!there) notice(t('lost'))
}

/** How large a window for the tab with this id will be, in pixels of the page: as its pane is now. */
export function roomOf(id) {
  const { w, h } = seen.value.get(id) ?? { w: 900, h: 700 }
  return { w: Math.min(Math.max(w, 560), 1200), h: Math.min(Math.max(h, 480), 900) }
}

/**
 * Opens a window of their own for `all`, with number `held` in front. `mouse` is what `windowAt` says; without it, the system finds a
 * place. `picture` hangs at the mouse and grows to that place, see leaving.js.
 */
export function tearOff(all, mouse = null, held = 0, picture = null) {
  const ids = all.map(idOf)
  if (refused(ids)) return
  const { w, h } = roomOf(ids[held])
  const px = (value) => Math.round(value * mouse.scale)
  // The mouse is on the tab in the new window.
  const place = mouse && { x: mouse.x - px(80), y: mouse.y - px(20), width: px(w), height: px(h) }
  picture?.grow(place)
  // It begins with the one in front. The others come as soon as it hears.
  return attempt(async () => give(await newWindow(`?at=${encodeURIComponent(JSON.stringify(all[held]))}`, place), all, {}, held))
}

/** Gives tabs back to the first window without a mouse. That one opens again if it was closed. */
export const giveBack = (all, held) => attempt(async () => give(await newWindow(''), all, {}, held))

/** `spotOf(x, y)` says where tabs go that are dropped there. */
export function listen(spotOf) {
  on('window', ({ from, message: { take, taken } }) => {
    if (taken) return underway.get(taken)?.()
    if (!take?.all.every(fine)) return
    if (!arrived.has(take.key)) {
      arrived.add(take.key)
      const { all, held, x, y } = take
      const spot = x === undefined ? null : spotOf(x, y)
      if (!spot && all.length === 1) open(all[0])
      else bring(all, spot ?? { pane: used().id }, { held })
    }
    passOn(from, { taken: take.key }).catch(() => {})
  })
}
