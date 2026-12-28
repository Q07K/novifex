// Reads the text of a terminal: what stands on the screen and above it, without colours, and without the line breaks that
// only come from its width.

/** One row as text. If the next one goes on with it, spaces at its end count, except the one where a wide letter had no room. */
function textOf(row, goesOn) {
  if (!goesOn) return row.translateToString(true)
  const text = row.translateToString(false)
  return row.getCell(row.length - 1)?.getChars() ? text : text.replace(/ $/, '')
}

/** The last `most` lines. Empty ones at the end are left out. `buffer` is one of xterm. */
export function linesOf(buffer, most = Infinity) {
  const lines = []
  let line = ''
  for (let y = buffer.length - 1; y >= 0 && lines.length < most; y--) {
    const row = buffer.getLine(y)
    line = textOf(row, buffer.getLine(y + 1)?.isWrapped) + line
    if (row.isWrapped && y > 0) continue
    if (line || lines.length) lines.push(line)
    line = ''
  }
  return lines.reverse()
}

/**
 * What shells write before a command: "PS C:\work> ", "C:\work>", "$ ", "me@pc:~$ ", "me@mac work % " of zsh,
 * "me@pc ~/work (main)> " of fish, "❯ ", each perhaps after "(venv) ".
 */
const PROMPT = /^(?:\([^()]+\) )?(?:PS [^>]*>+|[A-Z]:\\[^<>|"*?]*>|(?:\S+@\S+ ?\S* ?)?[$#](?= |$)|\S+@\S+ \S+(?: \([^()]+\))?(?: %|>)(?= |$)|[❯➜λ](?= |$))\s*/i
/**
 * Whether a shell waits for a command, by the last line of its terminal. A line with something after the prompt was not sent yet, or
 * its command has said nothing so far. `busy`: there are more programs than the shell. Some stay behind and do not matter, and what
 * the shell does itself is none.
 */
export function isWaiting(line, busy) {
  const prompt = PROMPT.exec(line)?.[0]
  return prompt === undefined ? !busy : !line.slice(prompt.length).trim()
}
/** Whether the shell has shown a prompt that is known here. */
export const hasPrompt = (lines) => lines.some((line) => PROMPT.test(line))
/**
 * Whether the shell is at something. What it does itself, such as copying in PowerShell, is no program, so only the screen tells:
 * either the last line is no prompt, or a command was sent that has printed nothing yet. Then the cursor stands in an empty row
 * below it. `known`: the prompt of this shell is one that is known here.
 */
export function isAtWork(buffer, known) {
  const line = linesOf(buffer, 1)[0] ?? ''
  const prompt = PROMPT.exec(line)?.[0]
  if (prompt === undefined) return known
  const row = buffer.getLine(buffer.baseY + buffer.cursorY)
  return line.length > prompt.length && Boolean(row) && !row.isWrapped && !row.translateToString(true).trim()
}
/** Git Bash writes this line above each "$ ". */
const ABOVE = /^\S+@\S+ (?:MINGW|MSYS|UCRT|CLANG)\w* /

/** The last command that printed something: { command, text }, or null if no line looks like the one of a command. */
export function lastCommand(lines) {
  let end = lines.length
  for (let n = lines.length - 1; n >= 0; n--) {
    const prompt = PROMPT.exec(lines[n])?.[0]
    if (prompt === undefined) continue
    const text = lines.slice(n + 1, end).join('\n').trimEnd()
    if (text.trim()) return { command: lines[n].slice(prompt.length).trim(), text }
    end = ABOVE.test(lines[n - 1] ?? '') ? n - 1 : n
  }
  return null
}

/** The end of a text, from the start of a line. Errors stand at the end, and a piece would keep only the beginning. */
export function endOf(text, most) {
  if (text.length <= most) return text
  const end = text.slice(-most)
  return `[cut]\n${end.slice(end.indexOf('\n') + 1)}`
}
