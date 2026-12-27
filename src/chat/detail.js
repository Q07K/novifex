// What the card of a question says about its own text.

/** The engine shows a sign like this if nobody could see it, or if it turns the text after it around. */
export const hasMarks = (text) => /\[U\+[\dA-F]{4,6}\]/.test(text)

/** The last lines that say something. A long text can end far below what fits on the card, after many empty lines. */
export const endOf = (text) =>
  text.split('\n').map((line) => line.trimEnd()).filter(Boolean).slice(-2).map((line) => (line.length > 160 ? `…${line.slice(-160)}` : line)).join('\n')
