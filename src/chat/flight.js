// The message box turns into the bubble of the message that was just sent, and the first screen of a new chat gives way
// to it (shared/decisions/send-box-becomes-bubble.md). Nothing here changes what is sent. A copy of the box does the
// moving; if the message does not show up soon, or the person asks for less motion, the app looks as it does without.
import { nextTick } from 'vue'

/** How long the copy waits for the bubble. */
const SOON = 1000
let flight = null

const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim()
const at = (el) => el.getBoundingClientRect()
const px = (n) => `${n}px`

/** A time as CSS writes it, in milliseconds. The build writes 200ms as .2s. */
export const milliseconds = (text) => parseFloat(text) * (text.endsWith('ms') ? 1 : 1000)

/** A copy that only shows: it is not clicked, not read out and not found by its name. */
function still(el, rect) {
  el.setAttribute('inert', '')
  el.setAttribute('aria-hidden', 'true')
  for (const inner of el.querySelectorAll('[popover], input[type=file]')) inner.remove()
  for (const inner of [el, ...el.querySelectorAll('[id]')]) inner.removeAttribute('id')
  Object.assign(el.style, { position: 'fixed', zIndex: 'var(--z-sticky)', margin: '0', pointerEvents: 'none', left: px(rect.left), top: px(rect.top), width: px(rect.width), height: px(rect.height) })
  return el
}

/** Removes what is on its way, also when the message could not be sent. */
export function cancel() {
  if (!flight) return
  clearTimeout(flight.timer)
  flight.ghost?.remove()
  flight.cover?.remove()
  flight = null
}

/** Call before the message leaves, to keep how the box looks. `opening` is the first message of a new chat. */
export function takeOff(box, words, { opening = false, working = false } = {}) {
  cancel()
  const field = box?.querySelector('textarea')
  const pane = box?.closest('section.pane')
  if (!box?.animate || !field || !pane || !words.trim() || matchMedia('(prefers-reduced-motion: reduce)').matches) return
  const rect = at(box)
  // A box that is not on screen, such as one in a hidden tab, has nowhere to fly from.
  if (!rect.width) return
  const skin = getComputedStyle(box)
  const type = getComputedStyle(field)
  const text = at(field)
  // The buttons of the box go along for the first moments and fade.
  const buttons = [...box.querySelectorAll('.line > .button, .line > .send')].map((el) => {
    const spot = at(el)
    const left = spot.left - rect.left
    const copy = el.cloneNode(true)
    Object.assign(copy.style, { position: 'absolute', margin: '0', bottom: px(rect.bottom - spot.bottom), width: px(spot.width), height: px(spot.height), ...(left > rect.width / 2 ? { right: px(rect.right - spot.right) } : { left: px(left) }) })
    return copy
  })
  const items = pane.querySelectorAll('.thread .item')
  const last = items[items.length - 1]
  flight = {
    words,
    opening,
    working,
    pane,
    rect,
    buttons,
    skin: { backgroundColor: skin.backgroundColor, outlineColor: skin.outlineColor, outlineWidth: skin.outlineWidth, outlineOffset: skin.outlineOffset },
    corner: skin.borderRadius,
    text: { left: text.left - rect.left + parseFloat(type.paddingLeft), top: text.top - rect.top + parseFloat(type.paddingTop), fontSize: type.fontSize, lineHeight: type.lineHeight },
    font: { fontFamily: type.fontFamily, fontWeight: type.fontWeight, color: type.color },
    last: last && { el: last, top: at(last).top },
    // The first screen leaves as one sheet: a copy of it, without the box that is on its way.
    sheet: opening ? { el: pane.cloneNode(true), rect: at(pane), ground: getComputedStyle(pane).backgroundColor } : null,
    rows: opening ? new Map([...document.querySelectorAll('[data-row]')].map((row) => [row.dataset.row, at(row).top])) : null,
  }
}

/** Puts the copy where the box was, before anything on screen changes. */
function raise() {
  if (flight.ghost) return
  const host = document.getElementById('app') ?? document.body
  if (flight.sheet) {
    const cover = still(flight.sheet.el, flight.sheet.rect)
    cover.querySelector('.box')?.style.setProperty('visibility', 'hidden')
    // Opaque, so that what comes underneath does not show through the words of what goes.
    cover.style.backgroundColor = flight.sheet.ground
    host.append(cover)
    flight.cover = cover
  }
  const ghost = document.createElement('div')
  const words = document.createElement('div')
  words.textContent = flight.words
  Object.assign(words.style, { position: 'absolute', left: px(flight.text.left), top: px(flight.text.top), fontSize: flight.text.fontSize, lineHeight: flight.text.lineHeight, whiteSpace: 'pre-wrap', overflowWrap: 'anywhere', ...flight.font })
  ghost.append(words, ...flight.buttons)
  still(ghost, flight.rect)
  Object.assign(ghost.style, { overflow: 'hidden', borderRadius: flight.corner, outlineStyle: 'solid', ...flight.skin })
  host.append(ghost)
  flight.ghost = ghost
  flight.written = words
}

/** The list of chats makes room for the new one. */
function settle(rows, time, easing) {
  for (const row of document.querySelectorAll('[data-row]')) {
    const stood = rows.get(row.dataset.row)
    if (stood === undefined) row.animate([{ opacity: 0 }, { opacity: 0, offset: 0.5 }, { opacity: 1 }], { duration: time, fill: 'backwards' })
    else if (stood !== at(row).top) row.animate([{ translate: `0 ${px(stood - at(row).top)}` }, { translate: '0 0' }], { duration: time, easing })
  }
}

/**
 * The message was taken. In a new chat the first screen is about to go, so the copy stands in for it until the bubble comes.
 * In a chat the box stays, and the copy only comes with the bubble: the message may wait its turn, or make none at all.
 */
export async function lift() {
  if (!flight) return
  const mine = flight
  mine.timer = setTimeout(cancel, SOON)
  if (!mine.opening) return
  raise()
  await nextTick()
  settle(mine.rows, milliseconds(token('--duration-normal')), token('--ease-out'))
}

/** Call when a message of the person appears. If it is the one on its way, the copy moves into its bubble. */
export function land(message, words) {
  if (!flight || !message || words.trim() !== flight.words.trim()) return
  // A message with the same words somewhere else is another one.
  if (!flight.opening && !flight.pane.contains(message)) return
  const bubble = message.querySelector('.bubble')
  const text = message.querySelector('.text')
  const pane = message.closest('section.pane')
  if (!bubble || !text || !pane || !at(bubble).width) return
  raise()
  const { ghost, cover, written, rect, buttons, opening, working, last } = flight
  clearTimeout(flight.timer)
  flight = null

  const time = milliseconds(token('--duration-normal'))
  const easing = token('--ease-out')
  const move = (el, frames, more) => el?.animate(frames, { duration: time, easing, fill: 'backwards', ...more })
  const late = [{ opacity: 0 }, { opacity: 0, offset: 0.5 }, { opacity: 1 }]

  const outer = pane.querySelector('.thread .outer')
  if (outer) outer.scrollTop = outer.scrollHeight
  const to = at(bubble)
  const there = at(text)
  const look = getComputedStyle(bubble)
  const type = getComputedStyle(text)
  // The earlier talk slides up. Measured before it is held lower for that.
  const pushed = last?.el.isConnected ? last.top - at(last.el).top : 0
  if (pushed > 0) move(pane.querySelector('.thread .inner'), [{ transform: `translateY(${px(pushed)})` }, { transform: 'none' }])

  // As wide as in the bubble from the start, so that the lines do not break anew on the way.
  written.style.width = px(text.offsetWidth + 1)
  ghost.style.borderRadius = look.borderRadius
  bubble.style.visibility = 'hidden'
  // Edges are moved, not scaled, so that the corners and the letters keep their shape.
  const flew = move(ghost, [
    { left: px(rect.left), top: px(rect.top), width: px(rect.width), height: px(rect.height), backgroundColor: ghost.style.backgroundColor, outlineColor: ghost.style.outlineColor, outlineWidth: ghost.style.outlineWidth, outlineOffset: ghost.style.outlineOffset },
    { left: px(to.left), top: px(to.top), width: px(to.width), height: px(to.height), backgroundColor: look.backgroundColor, outlineColor: 'transparent', outlineWidth: look.outlineWidth, outlineOffset: look.outlineOffset },
  ], { fill: 'both' })
  move(written, [
    { left: written.style.left, top: written.style.top, fontSize: written.style.fontSize, lineHeight: written.style.lineHeight },
    { left: px(there.left - to.left), top: px(there.top - to.top), fontSize: type.fontSize, lineHeight: type.lineHeight },
  ], { fill: 'both' })
  for (const button of buttons) move(button, [{ opacity: 1 }, { opacity: 0, offset: 0.2 }, { opacity: 0 }], { fill: 'both', easing: 'linear' })
  // The next message box comes where the old one was, within the same moment. In a new chat, all around it is new too.
  move(pane.querySelector(opening ? '.dock' : '.dock .box'), late, { easing: 'linear' })
  move(message.querySelector('.actions'), late, { easing: 'linear' })
  // What says that the model is at work comes when the bubble has landed.
  if (!working) move(pane.querySelector('.thread .at-work'), [{ opacity: 0 }, { opacity: 1 }], { delay: time })
  if (opening) {
    move(pane.querySelector('header'), late, { easing: 'linear' })
    move(cover, [{ opacity: 1 }, { opacity: 0, offset: 0.5 }, { opacity: 0 }], { easing: 'linear', fill: 'both' })
  }
  const done = () => {
    bubble.style.visibility = ''
    ghost.remove()
    cover?.remove()
  }
  flew.finished.then(done, done)
}
