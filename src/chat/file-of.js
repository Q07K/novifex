// A file that a text of the model names, and the picture in it. Both follow the folder: they come once the file is there,
// and change when it does.
import { computed, inject, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { contentOf, isSvg, pictureUrl, stampOf, svgUrl } from '../files/content.js'
import { useKnown } from '../files/known.js'
import { inApp, openOutside } from '../host.js'
import { drawing } from './svg.js'

/**
 * `path` is a function. `file`: {path, size, changed}, null if there is none in the folder of this chat, undefined as long as
 * nobody knows. Some texts belong to no folder, for example those beside a page.
 */
export function useFile(path) {
  const chat = inject('chat', null)
  const folder = computed(() => chat?.view.value?.card.folder ?? '')
  const known = computed(() => folder.value && useKnown(folder.value))
  const file = computed(() => {
    const found = known.value && path() ? known.value.of(path()) : null
    return found?.folder ? null : found
  })
  return {
    folder,
    file,
    again: () => known.value?.again(),
    /** Through the chat, because questions on the side open things over themselves and not over the main chat. */
    show: ({ line = 0, alone } = {}) => chat.show({ pane: 'files', folder: folder.value, path: file.value.path, line, chat: chat.id, ...(alone && { alone }) }),
    /** Only the app can open the Explorer. */
    explore: inApp ? () => openOutside(`${folder.value}/${file.value.path}`) : null,
  }
}

/** With the size, so that its place is right before it is drawn. Fails if the browser cannot read it. */
export async function sized(url) {
  const image = new Image()
  image.src = url
  await image.decode()
  return { url, width: image.naturalWidth, height: image.naturalHeight }
}

/** {url, width, height, text}, with the text of an SVG, or {problem} as in svg.js. */
export function drawn(svg) {
  const { text, ...rest } = drawing(svg)
  return text ? { ...rest, text, url: svgUrl(text) } : rest
}

async function read(folder, file) {
  const content = await contentOf(folder, file.path, stampOf(file))
  const { what } = content
  if (what.text && isSvg(file.path)) return what.text.cut ? { problem: 'svgLong' } : drawn(what.text.text)
  return what.picture ? sized(pictureUrl(content)) : { problem: 'noPicture' }
}

/** The size that a picture had last, by folder and path. Its place is kept while it loads again. */
const sizes = new Map()

/** `picture` as `drawn` gives it, or null as long as there is none. */
export function usePicture({ folder, file }) {
  const picture = shallowRef(null)
  const key = computed(() => (file.value ? `${folder.value} ${file.value.path}` : ''))
  watch(() => file.value && `${key.value} ${stampOf(file.value)}`, async (now) => {
    if (!now) return void (picture.value = null)
    const mine = key.value
    const found = await read(folder.value, file.value).catch(() => ({ problem: 'noPicture' }))
    // It has changed again meanwhile. Until the new one is there, the old one stays.
    if (!file.value || now !== `${key.value} ${stampOf(file.value)}`) return
    if (found.width) sizes.set(mine, { width: found.width, height: found.height })
    picture.value = found
  }, { immediate: true })
  return { picture, size: computed(() => sizes.get(key.value) ?? { width: 320, height: 180 }) }
}

/** Puts it on the clipboard as a picture, and an SVG as its text, too. */
export async function copyPicture({ url, width, height, text }) {
  const image = new Image()
  image.src = url
  await image.decode()
  // An SVG has no pixels of its own, and a small one would be a blur wherever it goes.
  const long = Math.max(width, height)
  const scale = Math.min(8192 / long, text ? Math.max(1, 1024 / long) : 1)
  const canvas = new OffscreenCanvas(Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale)))
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height)
  const png = await canvas.convertToBlob({ type: 'image/png' })
  await navigator.clipboard.write([new ClipboardItem({ 'image/png': png, ...(text && { 'text/plain': new Blob([text], { type: 'text/plain' }) }) })])
}

/** Whether an element is on the screen, or no further away than `margin`. */
export function useSeen(element, margin = '0px') {
  const seen = ref(false)
  const observer = new IntersectionObserver((all) => (seen.value = all.at(-1).isIntersecting), { scrollMargin: margin })
  watch(element, (now, old) => {
    if (old) observer.unobserve(old)
    if (now) observer.observe(now)
  }, { immediate: true, flush: 'post' })
  onBeforeUnmount(() => observer.disconnect())
  return seen
}
