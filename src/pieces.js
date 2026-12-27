// Pieces are what a person points at and brings into a message: a quote, a file, a line of a diff, an element of a page.
// All of them have one shape, so every screen can make them and only the message box has to know them.
import { reactive } from 'vue'

/** About 400 tokens. A model with a small window must be able to take several. */
const LONGEST = 1600
export const DRAG_TYPE = 'application/x-novifex-piece'

/**
 * kind: "quote" | "file" | "diff" | "element" | "layer" | "page" | "error" | "terminal", or "picture", see chat/pictures.js
 * title: a few words for the person. from: where it is, for example "src/a.css:12". text: what the model should see.
 */
export function piece({ kind, title, from = '', text = '', note = '' }) {
  const short = text.length > LONGEST ? `${text.slice(0, LONGEST)}\n[cut]` : text
  return { id: crypto.randomUUID(), kind, title, from, text: short, note }
}

/** What is written in the message box of each chat but not sent: {text, pieces}. "new" is the box of a new chat. See drafts.js. */
export const drafts = reactive({})
export function draftOf(chat) {
  drafts[chat] ??= { text: '', pieces: [] }
  // Read again: the value of the assignment would be the plain object, which nobody notices changing.
  return drafts[chat]
}
export const addPiece = (chat, item) => draftOf(chat).pieces.push(item)

/** The key of the last drag, for all windows of the app. No page that is shown inside of it can read this. */
const KEY = 'novifex-drag'

export function startDrag(event, item) {
  const key = crypto.randomUUID()
  localStorage.setItem(KEY, key)
  event.dataTransfer.setData(DRAG_TYPE, JSON.stringify({ key, item }))
  event.dataTransfer.setData('text/plain', item.text || item.title)
  event.dataTransfer.effectAllowed = 'copy'
}

/** The piece in a drop event, or null. A page can make one up, with a comment that would pass for one of the person. */
export function dropped(event) {
  const data = event.dataTransfer?.getData(DRAG_TYPE)
  const key = localStorage.getItem(KEY)
  return key && data?.includes(key) ? { ...JSON.parse(data).item, id: crypto.randomUUID() } : null
}

/**
 * Our end mark in every spelling that a small model could take for it, and the marks of chat templates. The same ones as
 * in src-tauri/engine/src/tools/marks.rs.
 */
const MARK = (() => {
  const end = String.raw`[\s\p{C}\p{M}/\\*_~=|#!\-]{0,8}(?:[eｅе]G[nｎ]G[dｄ]|끝)`.replaceAll('G', String.raw`[\s\p{C}\p{M}._\-]{0,3}`)
  const rest = String.raw`(?:[\s\p{C}\p{M}/\\*_~=\|#!:;.\-][^\[\]［］【】〔〕⟦⟧「」『』<>＜＞\n]{0,60})`
  const ours = String.raw`${end}${rest}?|\s*/\s*(?:tool|function|material|mcp|web|page|inst)s?${rest}?`
  const ofTemplates = String.raw`\s*(?:tool|function|im|start)s?${rest}|[\|｜][^<>\s]{1,60}[\|｜]`
  return RegExp(String.raw`([a-z0-9_\)\]])?(?:([\[［【〔⟦「『<＜])(${ours})[\]］】〕⟧」』>＞]|<(${ofTemplates})>|\[(\s*inst\s*)\])`, 'giu')
})()

/** What stands between the brackets in "x[end]" or "x[end - 1]". */
const INDEX = /^end(?:\s*[-+*/]\s*[A-Za-z0-9_]+)*$/

/** Round brackets end nothing. The index of a list in code keeps its meaning. */
const harmless = (text) => text.replace(MARK, (_, before = '', open, ...found) => {
  const words = (found[0] ?? found[1] ?? found[2]).trim()
  return before && open === '[' && INDEX.test(words) ? `${before}[ ${words} ]` : `${before}(${words})`
})

/**
 * A part of the line above a piece. It can hold words of a page, a file or a model, which must not close that line and go
 * on as the person. Only pairs of brackets stay, as in "src/[id]/page.js", because nothing would find a file without them.
 */
const bare = (text) => harmless(text.replace(/\[\[[^[\]|]+\]\]|\[[^[\]|]+\]|[[\]|]/g, (part) => (part.length > 1 && part.search(MARK) < 0 ? part : ' '))).replace(/\s+/g, ' ').trim()

/** The message as the model gets it: the pieces first, then what the person wrote. Pictures go next to it. */
export function toText({ text, pieces }) {
  const parts = pieces.filter(({ kind }) => kind !== 'picture').map((p) => {
    const head = [p.kind, p.title, p.from].map(bare).filter(Boolean).join(' | ')
    // The end mark must not appear inside, or the text could pass for the person's own words.
    const inside = harmless(p.text)
    // Its further lines stand in, so that the way back knows where the comment ends.
    return `[${head}]\n${inside}\n[end]${p.note ? `\nMy comment on it: ${p.note.replaceAll('\n', '\n  ')}` : ''}`
  })
  return [...parts, text.trim()].filter(Boolean).join('\n\n')
}
