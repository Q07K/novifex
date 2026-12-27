// How people write MCP servers down: a command line, lines of NAME=value, or the JSON that most servers show in their README.

/** 'npx -y "a b"' → ['npx', '-y', 'a b'] */
export function splitLine(line) {
  const words = line.match(/(?:"(?:\\"|[^"])*"|'[^']*'|[^\s"'])+/g) ?? []
  return words.map((word) => word.replace(/"((?:\\"|[^"])*)"|'([^']*)'/g, (_, double, single) => single ?? double.replaceAll('\\"', '"')))
}

/** The other way round, so that splitLine gives the same words again. */
export const joinLine = (words) => words.map((word) => (/^[^\s"']+$/.test(word) ? word : `"${word.replaceAll('"', '\\"')}"`)).join(' ')

/** Lines of NAME=value (or "Name: value" with ':') → {NAME: value}. Throws the first line that has no name. */
export function splitPairs(text, sign = '=') {
  const lines = text.split('\n').map((line) => line.trim()).filter(Boolean)
  return Object.fromEntries(lines.map((line) => {
    const at = line.indexOf(sign)
    if (at < 1) throw Error(line)
    return [line.slice(0, at).trim(), line.slice(at + 1).trim()]
  }))
}

export const joinPairs = (pairs = {}, sign = '=') => Object.entries(pairs).map(([name, value]) => `${name}${sign}${sign === ':' ? ' ' : ''}${value}`).join('\n')

/** A name the engine takes. */
export const tidyName = (name) => name.trim().replace(/[^\p{L}\p{N}_-]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 64)

const isServer = (value) => typeof value?.command === 'string' || typeof (value?.url ?? value?.serverUrl) === 'string'
const texts = (value) => Object.fromEntries(Object.entries(value ?? {}).map(([name, text]) => [name, String(text)]))

/**
 * The servers in a pasted text: `mcpServers` or `servers` with or without the braces around it, a list by name, or one
 * server alone. `skipped` are the names of servers that speak the old way that nobody builds any more.
 * Throws an Error with "json" (cannot be read) or "none" (nothing in it is a server).
 */
export function readServers(text) {
  // README files often show only the part that goes inside, and sometimes a comma or a comment too many.
  const plain = text.trim().replace(/^```\w*|```$/g, '').replace(/("(?:\\.|[^"\\])*")|\/\/.*$|\/\*[\s\S]*?\*\//gm, '$1').trim()
  const lean = plain.replace(/("(?:\\.|[^"\\])*")|,(?=\s*[}\]])/g, '$1').replace(/,$/, '')
  let json
  for (const attempt of [lean, `{${lean}}`]) {
    try {
      json = JSON.parse(attempt)
      break
    } catch {}
  }
  if (!json || typeof json !== 'object') throw Error('json')
  const list = json.mcpServers ?? json.servers ?? json.mcp?.servers ?? json
  const named = isServer(list) ? { [list.name ?? '']: list } : list
  const found = Object.entries(named).filter(([, value]) => isServer(value))
  if (!found.length) throw Error('none')
  const old = ([, value]) => value.type === 'sse' || value.transport === 'sse'
  const servers = found.filter((entry) => !old(entry)).map(([name, value]) => {
    const url = value.url ?? value.serverUrl
    return url
      ? { name: tidyName(name), url, headers: texts(value.headers) }
      : { name: tidyName(name), command: value.command, args: (value.args ?? []).map(String), env: texts(value.env) }
  })
  return { servers, skipped: found.filter(old).map(([name]) => name) }
}
