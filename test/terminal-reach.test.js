// Who can reach a shell: the pages of our windows, and nothing that such a page shows. That a window of another name
// cannot either is tested in src-tauri/src/terminal.rs.
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

const file = (path) => readFile(new URL(`../${path}`, import.meta.url), 'utf8')
const edge = ['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')).find(existsSync)

/**
 * The ways in which a page calls the desktop app, see scripts/ipc-protocol.js in the tauri crate. On Windows, Tauri puts
 * its functions and their key into every frame. They need "fetch" or "chrome.webview", so neither may work there.
 */
const attack = (name) => `<script>
  const text = JSON.stringify({ cmd: 'terminal_open', payload: {}, callback: 1, error: 2 })
  for (const run of [
    () => fetch('http://ipc.localhost/terminal_open?${name}', { method: 'POST', body: text }),
    () => navigator.sendBeacon('http://ipc.localhost/terminal_type?${name}', text),
    () => (new Image().src = 'http://ipc.localhost/terminal_shells?${name}'),
    () => window.__TAURI_INTERNALS__.invoke('terminal_open'),
    () => window.ipc.postMessage(text),
    () => window.chrome.webview.postMessage(text),
  ]) try { run()?.catch?.(() => {}) } catch {}
  parent.postMessage({ ran: typeof chrome }, '*')
</script>`

test('a page in a frame of ours does not reach a shell', { skip: !edge && 'needs Microsoft Edge', timeout: 120_000 }, async () => {
  const frame = await file('src/public/frame.html')
  assert.match(await file('src/design/Frame.vue'), /<iframe[^>]* sandbox="allow-scripts"/)
  // Stands for the page of a window, with what Tauri puts into it.
  const app = `<!doctype html><title>App</title><iframe id="held" sandbox="allow-scripts" src="/frame"></iframe><img src="/wait" alt=""><script>
    window.__TAURI_INTERNALS__ = { invoke: () => fetch('/called') }
    window.ipc = { postMessage: () => fetch('/called') }
    addEventListener('message', ({ source, data }) => {
      if (data.ready) source.postMessage({ page: ${JSON.stringify(attack('held')).replaceAll('<', '\\u003c')} }, '*')
      if (data.ran && source === held.contentWindow) fetch('/ran?chrome=' + data.ran)
    })
  </script>${attack('free')}`
  const calls = []
  const server = createServer(({ url, headers }, response) => {
    if (url === '/wait') return void setTimeout(() => response.end(), 4000)
    if (headers.host.startsWith('ipc.')) calls.push(url)
    if (/^\/(called|ran)/.test(url)) calls.push(url)
    response.setHeader('content-type', 'text/html').end(url === '/' ? app : url === '/frame' ? frame : '')
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const folder = await mkdtemp(join(tmpdir(), 'novifex-reach-'))
  try {
    const { port } = server.address()
    const flags = ['--headless=new', '--no-first-run', '--no-proxy-server', `--user-data-dir=${folder}`, `--host-resolver-rules=MAP ipc.localhost:80 127.0.0.1:${port}, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1`, '--dump-dom', `http://127.0.0.1:${port}/`]
    await new Promise((done, fail) => execFile(edge, flags, { windowsHide: true, maxBuffer: 1 << 26 }, (error) => (error ? fail(error) : done())))
  } finally {
    server.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {})
  }
  // It ran in the frame. The same page outside of it gets there in every way that a browser has without the app.
  const free = ['/called', '/called', '/ran?chrome=undefined', '/terminal_open?free', '/terminal_shells?free', '/terminal_type?free']
  assert.deepEqual(calls.sort(), free)
})

test('a view of the browser is no page of Tauri, so there is nothing in it to call a shell with', async () => {
  const places = ['src-tauri/src/browser.rs', ...(await readdir(new URL('../src-tauri/src/browser', import.meta.url)).catch(() => [])).map((name) => `src-tauri/src/browser/${name}`)]
  for (const place of places) assert.doesNotMatch(await file(place), /\b(WebviewBuilder|WebviewWindowBuilder|add_child|initialization_script)\b/, place)
  assert.match(await file('src-tauri/src/browser/webview2.rs'), /CreateCoreWebView2/)
})
