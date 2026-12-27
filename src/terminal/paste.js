// What happens to a text before it goes to a shell. A shell runs a line as soon as it ends, and some control characters
// are keys that do more than writing. The text can come from a web page or from a model.

/** Control characters except tab and line ends, and those that turn the direction, which make a command look like another one. */
const CONTROL = /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/g

/** Without control characters and without the line end at the end, so that the last line does not run by itself. */
export const clean = (text) => text.replace(/\r\n?/g, '\n').replace(CONTROL, '').replace(/\n+$/, '')

/** Several lines as one. The sign at the end of a line that goes on belongs to the line end: \ of bash, ` of PowerShell, ^ of cmd. */
export const oneLine = (text) => text.trim().replace(/(?:[ \t]+[\\`^])?[ \t]*\n\s*/g, ' ')

/** As the keyboard would send it. `marked`: the program has asked to know what was pasted, and does not run it line by line. */
export function toKeys(text, marked) {
  const typed = text.replaceAll('\n', '\r')
  return marked ? `\x1b[200~${typed}\x1b[201~` : typed
}
