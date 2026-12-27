// What the engine says, in the language of the person. The texts are in engine-korean.js.
import { translateWith } from './engine.js'
import { coverToKorean, resultToKorean, titleToKorean, toKorean } from './engine-korean.js'
import { language } from './words.js'

/** An error, a notice or a reason of the engine. What is not known stays as it is, so this can be used on any text. */
export const fromEngine = (text) => (language.value === 'ko' ? toKorean(text) : text)

/** The title that the engine gives to a tool call. */
export const titleFromEngine = (title) => (language.value === 'ko' ? titleToKorean(title) : title)

/** The result of a tool call. `call` is {tool, ok}. */
export const resultFromEngine = (text, call) => (language.value === 'ko' ? resultToKorean(text, call) : text)

/** What "always" would cover, as the engine says it. */
export const coverFromEngine = (text) => (language.value === 'ko' ? coverToKorean(text) : text)

translateWith(fromEngine)
