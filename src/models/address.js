// Addresses of model servers as people type and paste them.

import { isHere } from '../browser/addresses.js'

/** Addresses to try for what was typed, the best one first. Empty if it cannot be an address. */
export function repair(typed) {
  const text = typed.trim().replace(/^["'`<]+|["'`>]+$/g, '')
  const scheme = /^([a-z][a-z\d+.-]*):\/\//i.exec(text)?.[1].toLowerCase()
  // Some browsers would take a sentence as the name of a computer.
  if (!text || /\s/.test(text) || (scheme && !['http', 'https'].includes(scheme))) return []
  let url
  try {
    url = new URL(scheme ? text : `http://${text}`)
  } catch {
    return []
  }
  if (url.username || url.password) return []
  // Servers write "listening on 0.0.0.0", but nobody can call that address.
  if (['0.0.0.0', '[::]'].includes(url.hostname)) url.hostname = '127.0.0.1'
  if (!scheme && place(url.href) === 'away') url.protocol = 'https:'
  // The address of one function of the server is often copied instead of the common beginning.
  const path = url.pathname.replace(/\/+$/, '').replace(/\/(chat\/completions|completions|models|embeddings|responses)$/, '')
  const paths = !path ? ['/v1'] : /\/v\d/.test(path) ? [path] : [path, `${path}/v1`]
  // Windows tries "localhost" as ::1 first and waits two seconds if the server only listens on 127.0.0.1.
  const port = url.port && `:${url.port}`
  const hosts = url.hostname === 'localhost' ? [`127.0.0.1${port}`, url.host] : [url.host]
  return hosts.flatMap((host) => paths.map((p) => `${url.protocol}//${host}${p}`))
}

/** Where a server is: "here" (this computer), "near" (the own network) or "away". In doubt "away". */
export function place(address) {
  let host
  try {
    host = new URL(address).hostname.replace(/^\[|\]$/g, '')
  } catch {
    return 'away'
  }
  if (isHere(address)) return 'here'
  if (/^\d+\.\d+\.\d+\.\d+$/.test(host)) {
    return /^(10|192\.168|169\.254|172\.(1[6-9]|2\d|3[01])|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7]))\./.test(host) ? 'near' : 'away'
  }
  if (host.includes(':')) return /^(f[cd]|fe[89ab])/.test(host) ? 'near' : 'away'
  return !host.includes('.') || /\.(local|lan|internal|home\.arpa|ts\.net)$/.test(host) ? 'near' : 'away'
}

/** "http://127.0.0.1:8000/v1" → "127.0.0.1:8000" */
export const short = (address) => address.replace(/^https?:\/\//, '').replace(/\/v1$/, '')

/** Whether requests to this address leave the person's own network. */
export const isOutside = (address) => URL.canParse(address) && place(address) === 'away'
