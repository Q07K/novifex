// What a person has changed in a result and not saved yet. It outlives the tab.
import { reactive } from 'vue'
import { change, wordsOf } from './source.js'

/**
 * By "chat/name": {version, from, base, changes}. `from` is the text of `version`, where it started. `base` is what the
 * person wrote over it in the source, or the same. `changes` were made by pointing: {mark, selector, name, value}.
 */
export const edits = reactive({})

/** Names of changes, as texts.js calls them. All but the first are styles. */
export const FIELDS = { words: 'words', color: 'color', 'background-color': 'background', fill: 'fill', stroke: 'stroke', 'font-size': 'fontSize', padding: 'padding', margin: 'margin' }

/** "8 16" → "8px 16px". People leave out the unit. */
export const withUnit = (text) => text.trim().replace(/(?<=^|\s)-?\d*\.?\d+(?=\s|$)/g, '$&px')

/** For `change` of source.js, and for the shown page. */
export const partsOf = ({ name, value }) => (name === 'words' ? { words: value } : { styles: { [name]: value } })

/** The text with everything in it. No change adds or takes away a tag, so the marks of the others stay right. */
export const textOf = ({ base, changes }) => changes.reduce((text, one) => change(text, one.mark, partsOf(one)), base)

/** One more change. It takes the place of an earlier one of the same kind, and words that are the old ones are none. */
export function withChange(base, changes, one) {
  const is = (other) => other.mark === one.mark && other.name === one.name
  if (one.name === 'words' && one.value === wordsOf(base, one.mark)) return changes.filter((other) => !is(other))
  return changes.some(is) ? changes.map((other) => (is(other) ? one : other)) : [...changes, one]
}
