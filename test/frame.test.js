import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { describe, test } from 'node:test'
import { webkit } from 'playwright-core'

const file = (path) => readFile(new URL(`../${path}`, import.meta.url), 'utf8')
const edge = ['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')).find(existsSync)
const skip = !edge && 'needs Microsoft Edge'

test('the frame keeps its three locks', async () => {
  const [frame, screen] = [await file('src/public/frame.html'), await file('src/design/Frame.vue')]
  assert.equal(
    /http-equiv="Content-Security-Policy"\s+content="([^"]*)"/.exec(frame)[1],
    "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; frame-src 'none'; base-uri 'none'; form-action 'none'; require-trusted-types-for 'script'; trusted-types default",
  )
  assert.ok(frame.indexOf('Content-Security-Policy"') < frame.indexOf('<script'), 'the policy comes before any script')
  assert.match(frame, /page\.sandbox = 'allow-scripts'\n/)
  assert.match(screen, /<iframe[^>]* sandbox="allow-scripts"/)
})

/** Stands for the app: shows each page in a frame of its own and notes what they say. */
const app = (pages) => `<!doctype html><title>App</title><pre id="out"></pre><img src="/wait" alt=""><script>
const all = { got: {}, elsewhere: 0 }, pages = new Map()
for (const page of ${JSON.stringify(pages).replaceAll('<', '\\u003c')}) {
  const frame = document.createElement('iframe')
  frame.sandbox = 'allow-scripts'
  frame.src = '/frame'
  document.body.append(frame)
  pages.set(frame.contentWindow, page)
}
addEventListener('message', ({ source, data }) => {
  if (!pages.has(source)) all.elsewhere++
  else if (data.ready) source.postMessage({ page: pages.get(source) }, '*')
  else Object.assign(all.got, data.got)
  out.textContent = JSON.stringify(all)
})
</script>`

/** Nothing leaves this computer, also not what Edge wants for itself: only our names lead anywhere, to another address here. */
const LED_BACK = 'MAP *.leak.test 127.0.0.2, MAP * ~NOTFOUND'

/**
 * Shows the pages and returns what they say they reached, which hosts the browser thought of (`names`), and which
 * addresses besides ours it looked for or connected to (`found`).
 */
async function show(frame, pages, rules = LED_BACK) {
  const folder = await mkdtemp(join(tmpdir(), 'novifex-frame-'))
  const server = createServer(({ url }, response) => {
    // Edge prints the page and ends when everything is loaded, so this picture takes a while.
    if (url === '/wait') return void setTimeout(() => response.end(), 4000)
    response.setHeader('content-type', 'text/html').end(url === '/' ? app(pages) : url === '/frame' ? frame : '')
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const { port } = server.address()
  try {
    const log = join(folder, 'net.json')
    const flags = ['--headless=new', '--no-first-run', '--no-proxy-server', `--user-data-dir=${join(folder, 'profile')}`, `--log-net-log=${log}`, `--host-resolver-rules=${rules}, EXCLUDE 127.0.0.1`, '--dump-dom', `http://127.0.0.1:${port}/`]
    const html = await new Promise((done, fail) => execFile(edge, flags, { windowsHide: true, maxBuffer: 1 << 26 }, (error, out) => (error ? fail(error) : done(out))))
    const { events, constants } = JSON.parse(await readFile(log, 'utf8'))
    assert.ok(events.length > 50, 'the browser kept a log')
    const said = JSON.parse(/<pre id="out">(.*?)<\/pre>/s.exec(html)[1].replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&'))
    const names = [...new Set(JSON.stringify(events).match(/[\w-]+\.leak\.test/g))].sort()
    const search = ['HOST_RESOLVER_MANAGER_REQUEST', 'TCP_CONNECT_ATTEMPT'].map((name) => constants.logEventTypes[name])
    const places = events.filter(({ type }) => search.includes(type)).map(({ params }) => params?.host ?? params?.address)
    const found = [...new Set(places)].filter((place) => place && !/127\.0\.0\.1|~notfound/i.test(place))
    if (process.env.SHOW) console.log(said, names, found)
    return { ...said, names, found }
  } finally {
    server.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {})
  }
}

const leave = (code) => `<script>setTimeout(() => { ${code} }, 300); setTimeout(() => parent.postMessage({ got: { 'still here': true } }, '*'), 900)</script>`
const arrived = `<script>parent.postMessage({got:{arrived:true}},'*')<\\/script>`

/** The frame without its guard, to see that a test notices when something gets out. */
const unlocked = async () =>
  (await file('src/public/frame.html'))
    .replace('(${guard})(${harmless});', '')
    .replace('start + harmless(data.page)', 'start + data.page')
    .replace("; require-trusted-types-for 'script'; trusted-types default", '')

// Each starts a browser with a profile of its own, so they need not wait for each other.
describe('in a real browser', { skip, concurrency: true, timeout: 120_000 }, () => {
  test('a hostile page reaches neither the app nor the network', async () => {
    const { got, names, elsewhere } = await show(await file('src/public/frame.html'), [await file('test/escape.html')])
    assert.deepEqual(names, [])
    assert.deepEqual(Object.entries(got).filter(([, value]) => String(value).startsWith('reached')), [])
    assert.deepEqual(Object.entries(got).filter(([name, value]) => name.startsWith('link') && !/^links: 0$|Error$/.test(value)), [])
    assert.ok(Object.keys(got).length > 30, 'the page did try')
    // What the page says to the app directly does not come from the frame, so the app ignores it.
    assert.ok(elsewhere > 0)
  })

  test('a page that opens another address gets nowhere', async () => {
    const pages = [
      leave(`location.href = 'http://location.leak.test/?secret'`),
      leave(`const a = document.createElement('a'); a.href = 'http://anchor.leak.test/?secret'; a.click()`),
      `<meta http-equiv="refresh" content="0; url=http://refresh.leak.test/?secret">`,
      leave(`location.href = 'data:text/html,${arrived}'`),
      leave(`location.href = URL.createObjectURL(new Blob(["${arrived}"], { type: 'text/html' }))`),
      leave(`location.href = 'javascript:"<link rel=prerender href=http://script.leak.test/>"'`),
      leave(`location.href = 'http://127.0.0.3:9/?secret'`),
    ]
    const frame = await file('src/public/frame.html')
    // The browser connects to a host before it asks whether the page may go there. So the app tells it to find none.
    const [, rules] = /--no-proxy-server --host-resolver-rules="([^"]*)"/.exec(await file('src-tauri/src/windows/win32.rs'))
    const [held, free] = await Promise.all([show(frame, pages, rules), show(frame, pages)])
    for (const { got, names } of [held, free]) {
      assert.equal(got.arrived, undefined)
      assert.deepEqual(names, ['anchor.leak.test', 'location.leak.test', 'refresh.leak.test'])
    }
    assert.deepEqual(held.found, [])
    assert.ok(free.found.includes('127.0.0.2:80'), 'control: without that, it connects')
  })

  test('the tests above can see a page that gets out', async () => {
    const open = await unlocked()
    const { got, names, found } = await show(open, [await file('test/escape.html')])
    assert.ok(found.includes('127.0.0.2:80'))
    for (const name of ['prerender-static', 'preconnect-made']) assert.ok(names.includes(`${name}.leak.test`), name)
    assert.notEqual(got['link: weakened'], 'links: 0')
    assert.equal(got['a call'], 'reached: can call')
  })
})

/** Like `show`. WebKit keeps no log, so everything goes through a proxy that notes which hosts it was asked for. */
async function showInWebKit(frame, pages) {
  const found = new Set()
  const proxy = createServer(({ url }, response) => (found.add(new URL(url).hostname), response.end())).on('connect', ({ url }, socket) => (found.add(url.split(':')[0]), socket.end()))
  const server = createServer(({ url }, response) => response.setHeader('content-type', 'text/html').end(url === '/' ? app(pages) : url === '/frame' ? frame : ''))
  await Promise.all([proxy, server].map((one) => new Promise((done) => one.listen(0, '127.0.0.1', done))))
  const browser = await webkit.launch({ proxy: { server: `http://127.0.0.1:${proxy.address().port}`, bypass: '127.0.0.1' } })
  try {
    const page = await browser.newPage()
    await page.goto(`http://127.0.0.1:${server.address().port}/`)
    await page.waitForTimeout(5000)
    const said = JSON.parse(await page.textContent('#out'))
    if (process.env.SHOW) console.log(said, found)
    return { ...said, found: [...found].filter((host) => /leak\.test|127\.0\.0\.3/.test(host)).sort() }
  } finally {
    await browser.close()
    for (const one of [proxy, server]) one.close()
  }
}

// macOS and Linux show the app in WebKit. The one for these tests cannot make calls, so that lock is only tried in Edge.
const lacking = !existsSync(webkit.executablePath()) && 'NOT CHECKED: needs WebKit, get it with "npx playwright-core install webkit"'
describe('in WebKit', { skip: process.env.BOTH_ENGINES !== '1' && lacking, concurrency: true, timeout: 60_000 }, () => {
  test('a hostile page reaches neither the app nor the network', async () => {
    const { got, found, elsewhere } = await showInWebKit(await file('src/public/frame.html'), [await file('test/escape.html')])
    assert.deepEqual(found, [])
    assert.deepEqual(Object.entries(got).filter(([, value]) => String(value).startsWith('reached')), [])
    assert.deepEqual(Object.entries(got).filter(([name, value]) => name.startsWith('link') && !/^links: 0$|Error$/.test(value)), [])
    assert.ok(Object.keys(got).length > 30, 'the page did try')
    assert.ok(elsewhere > 0)
  })

  test('a page that opens another address gets nowhere', async () => {
    const pages = [
      leave(`location.href = 'http://location.leak.test/?secret'`),
      leave(`const a = document.createElement('a'); a.href = 'http://anchor.leak.test/?secret'; a.click()`),
      `<meta http-equiv="refresh" content="0; url=http://refresh.leak.test/?secret">`,
      leave(`location.href = 'data:text/html,${arrived}'`),
      leave(`location.href = URL.createObjectURL(new Blob(["${arrived}"], { type: 'text/html' }))`),
    ]
    const { got, found } = await showInWebKit(await file('src/public/frame.html'), pages)
    assert.equal(got.arrived, undefined)
    assert.deepEqual(found, [])
  })

  test('the tests above can see a page that gets out', async () => {
    const bare = '<script>parent.postMessage({ ready: true }, "*")</script><img src="http://seen.leak.test/">'
    assert.deepEqual((await showInWebKit(bare, ['x'])).found, ['seen.leak.test'])
    const { got } = await showInWebKit(await unlocked(), [await file('test/escape.html')])
    assert.notEqual(got['link: weakened'], 'links: 0')
  })
})
