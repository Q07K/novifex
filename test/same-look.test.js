// The app shows its screens in the web engine of the system: Edge's on Windows, WebKit on macOS and Linux. This opens every
// scene in both and compares where each element is, how it is coloured, and which one has the keyboard.
// PICTURES=<folder> also keeps a picture of every scene, BOTH_ENGINES=1 makes a missing engine a failure, and HALF=0 or 1
// does every other scene, so that two can run at once.
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdir, mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, describe, test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium, webkit } from 'playwright-core'
import { build } from 'vite'
import { NOW, SCENES, serve } from '../scripts/scenes.mjs'

const edge = [...['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')), chromium.executablePath()].find(existsSync)
const missing = !edge ? 'needs Microsoft Edge' : !existsSync(webkit.executablePath()) && 'NOT COMPARED: needs WebKit, get it with "npx playwright-core install webkit"'
const must = process.env.BOTH_ENGINES === '1'

/** Differences that stay, each with its reason. `what` is a selector, `only` the values that may differ. */
const STAY = []

/** Runs in the page. Everything that can be seen, by its place in the document. */
function look(stay) {
  const seen = {}
  const walk = (parent, path) => [...parent.children].forEach((element, n) => {
    const style = getComputedStyle(element)
    const { x, y, width, height } = element.getBoundingClientRect()
    if (style.display === 'none' || element.matches('script, style, .unseen')) return
    const name = `${path}>${element.tagName.toLowerCase()}${n}`
    if (style.visibility === 'visible' && width && height) {
      seen[name] = {
        label: `${element.tagName.toLowerCase()}.${element.getAttribute('class') ?? ''} "${(element.textContent || element.value || element.ariaLabel || '').trim().slice(0, 30)}"`,
        x, y, width, height, colour: style.color, ground: style.backgroundColor, size: style.fontSize, weight: style.fontWeight, face: style.fontFamily.replaceAll('"', ''),
        focus: element === document.activeElement,
      }
      for (const { what, only } of stay) if (element.matches(what)) for (const key of only) delete seen[name][key]
    }
    if (element.tagName !== 'svg') walk(element, name)
  })
  walk(document.body, '')
  return seen
}

/** What differs between two looks, in words. A pixel more or less comes from rounding. */
function between(one, other) {
  const all = []
  for (const name of new Set([...Object.keys(one), ...Object.keys(other)])) {
    const [a, b] = [one[name], other[name]]
    if (!a || !b) all.push(`${(a ?? b).label} is only in ${a ? 'Edge' : 'WebKit'}`)
    else for (const key of Object.keys(a)) if (key !== 'label' && key in b && (typeof a[key] === 'number' ? Math.abs(a[key] - b[key]) > 1 : a[key] !== b[key])) all.push(`${a.label}: ${key} ${a[key]} in Edge, ${b[key]} in WebKit`)
  }
  return all
}

/** Something of the app is there. */
const OPEN = '[role=tree], .start, form, fieldset'

const wait = (time) => new Promise((done) => setTimeout(done, time))

/** Does `work` until it does not fail any more. */
async function patient(work) {
  for (let n = 0; ; n++) {
    try {
      return await work()
    } catch (error) {
      if (n > 60) throw error
    }
    await wait(100)
  }
}

/** Waits until nothing moves any more. A person does not press anything earlier either. */
async function rest(page) {
  for (let [before, still, n] = ['', 0, 0]; still < 3 && n < 50; n++) {
    await wait(80)
    const now = JSON.stringify(await page.evaluate(look, []))
    still = now === before ? still + 1 : 0
    before = now
  }
}

/** Opens the scene and does what leads to it. */
async function play(page, url, scene) {
  await page.goto(url)
  await page.waitForSelector(scene.at ? '.pane' : OPEN)
  if (scene.open) {
    await patient(() => page.evaluate(scene.open))
    await page.waitForSelector('[role=log]')
  }
  if (scene.keys) await rest(page).then(() => page.keyboard.press(scene.keys))
  for (const step of scene.act ?? []) {
    await rest(page)
    await patient(() => page.evaluate(step))
  }
  await page.evaluate(() => document.fonts.ready)
  // Until here the clock has to run, because Vue takes a click in the same millisecond as one from before the button was there.
  await page.clock.setFixedTime(NOW + 30_000)
}

/** What differs once both have come to rest. A busy computer can let one of them wait longer than the other. */
async function compare(pages, scene) {
  let before, found
  for (let [still, n] = [0, 0]; still < (found?.length ? 15 : 4) && n < 100; n++) {
    const looks = await Promise.all(pages.map((page) => page.evaluate(look, [...STAY, ...(scene.focus ? [] : [{ what: '*', only: ['focus'] }])])))
    const now = JSON.stringify(looks)
    still = now === before ? still + 1 : 0
    before = now
    found = between(...looks)
    await wait(100)
  }
  return found
}

/** The controls we draw ourselves, in every state. Their computed styles say little about what an engine draws. */
const BOARD = `<div style="display:flex;gap:8px;padding:8px;width:max-content;background:var(--color-canvas)">${['checkbox', 'radio'].flatMap((type) => ['', 'checked', 'disabled', 'checked disabled'].map((state) => `<input type="${type}" ${state}>`)).join('')}</div>`

/** Runs in a page: how much two pictures differ, as the share of points that are clearly another colour. */
async function apart(pictures) {
  const [one, other] = await Promise.all(pictures.map(async (data) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob())
    const canvas = new OffscreenCanvas(image.width, image.height).getContext('2d')
    canvas.drawImage(image, 0, 0)
    return canvas.getImageData(0, 0, image.width, image.height).data
  }))
  if (one.length !== other.length) return 1
  let count = 0
  for (let n = 0; n < one.length; n += 4) if ([0, 1, 2].some((c) => Math.abs(one[n + c] - other[n + c]) > 64)) count++
  return count / (one.length / 4)
}

describe('both engines show the same', { skip: !must && missing, concurrency: 4, timeout: 600_000 }, () => {
  let folder
  const browsers = []
  before(async () => {
    assert.ok(!missing, missing)
    folder = await mkdtemp(join(tmpdir(), 'novifex-look-'))
    const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
    await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
    browsers.push(await chromium.launch({ executablePath: edge, ignoreDefaultArgs: ['--hide-scrollbars'] }), await webkit.launch())
  })
  after(async () => {
    await Promise.all(browsers.map((browser) => browser.close()))
    if (folder) await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
  })

  for (const colorScheme of ['light', 'dark']) {
    test(`our own controls, ${colorScheme}`, async () => {
      const server = await serve(folder, SCENES[0])
      const contexts = await Promise.all(browsers.map((browser) => browser.newContext({ deviceScaleFactor: 2, colorScheme })))
      try {
        const pages = await Promise.all(contexts.map((context) => context.newPage()))
        const pictures = await Promise.all(pages.map(async (page) => {
          await page.goto(server.url)
          await page.waitForSelector(OPEN)
          await page.evaluate((board) => (document.body.innerHTML = board), BOARD)
          return (await page.locator('body > div').screenshot()).toString('base64')
        }))
        const blank = await contexts[0].newPage()
        const share = await blank.evaluate(apart, pictures)
        // Smooth edges differ a little. With the controls of the engines themselves, it is more than 0.05.
        assert.ok(share < 0.02, `${share} of the points differ`)
      } finally {
        await Promise.all(contexts.map((context) => context.close()))
        server.close()
      }
    })
  }

  test('a click gives the keyboard to the same thing', async () => {
    const server = await serve(folder, SCENES[0])
    try {
      const [edge, webkit] = await Promise.all(browsers.map(async (browser) => {
        const page = await browser.newPage()
        await page.goto(server.url)
        await page.waitForSelector(OPEN)
        const ids = await page.evaluate(() => {
          document.body.innerHTML = `<button id="button">a</button> <button id="off" disabled>a</button> <button id="dragged" draggable="true">a</button> <a id="link" href="#a">a</a>
            <input id="tick" type="checkbox"> <input id="one" type="radio"> <label id="words"><input id="named" type="checkbox"> a</label> <input id="text"> <textarea id="lines"></textarea>
            <select id="select"><option>a</select> <details><summary id="more">a</summary></details> <p id="nothing">a</p> <div id="place" tabindex="-1">a <button id="inside">a</button></div>`
          return [...document.querySelectorAll('[id]')].map(({ id }) => id)
        })
        const got = {}
        for (const id of ids) {
          const { x, y, width, height } = await page.locator(`#${id}`).boundingBox()
          await page.mouse.click(id === 'words' ? x + width - 3 : x + width / 2, y + height / 2)
          // The list of a select lies over the page until it is closed.
          if (id === 'select') await page.keyboard.press('Escape')
          got[id] = await page.evaluate(() => new Promise((done) => setTimeout(() => done(`${document.activeElement.id}${document.activeElement.matches(':focus-visible') ? ' with a ring' : ''}${document.activeElement.checked ? ' ticked' : ''}`), 20)))
        }
        await page.close()
        return got
      }))
      assert.deepEqual(webkit, edge)
      assert.deepEqual([edge.button, edge.dragged, edge.link, edge.words, edge.inside], ['button', 'dragged', 'link', 'named ticked', 'inside'])
    } finally {
      server.close()
    }
  })

  test('what a click opens gives the keyboard back to its button', async () => {
    const server = await serve(folder, SCENES.find(({ name }) => name === 'the start'))
    try {
      const all = await Promise.all(browsers.map(async (browser) => {
        const page = await browser.newPage({ locale: 'ko-KR' })
        await page.goto(server.url)
        await page.waitForSelector(OPEN)
        await rest(page)
        const holder = () => page.evaluate(() => `${document.activeElement.localName} ${document.activeElement.ariaLabel ?? document.activeElement.textContent.trim()}`)
        const got = []
        for (const [button, opened] of [[page.getByRole('button', { name: '단축키' }).first(), 'dialog[open]'], [page.locator('button[aria-haspopup=menu]:visible').first(), ':popover-open']]) {
          await button.click()
          await page.waitForSelector(opened)
          await page.keyboard.press('Escape')
          await page.waitForSelector(opened, { state: 'hidden' })
          await rest(page)
          got.push(await holder())
        }
        await page.close()
        return got
      }))
      assert.deepEqual(all[1], all[0])
      assert.match(all[0][0], /^button 단축키/)
      assert.match(all[0][1], /^button ./)
    } finally {
      server.close()
    }
  })

  test('code is in the font that comes with the app', async () => {
    const server = await serve(folder, SCENES[0])
    try {
      for (const browser of browsers) {
        const page = await browser.newPage()
        await page.goto(server.url)
        await page.waitForSelector(OPEN)
        const [latin, korean, ...states] = await page.evaluate(async () => {
          document.body.innerHTML = '<code>iiiiiiiiii</code><code>가나다라마</code><code><b>i</b></code>'
          await new Promise(requestAnimationFrame)
          await document.fonts.ready
          return [...[...document.querySelectorAll('body > code')].slice(0, 2).map((one) => one.getBoundingClientRect().width), ...[...document.fonts].filter((font) => font.family.includes('D2Coding')).map((font) => font.status)]
        })
        assert.deepEqual(states, ['loaded', 'loaded'])
        assert.ok(Math.abs(latin - korean) < 0.1, `five Korean letters are as wide as ten others: ${korean} and ${latin}`)
        await page.close()
      }
    } finally {
      server.close()
    }
  })

  for (const [n, scene] of SCENES.entries()) {
    if (process.env.HALF && n % 2 !== Number(process.env.HALF)) continue
    test(scene.name, async () => {
      const servers = await Promise.all(browsers.map(() => serve(folder, scene)))
      // Without motion, nothing is caught halfway. Every other scene is dark, because the colours come from the same tokens.
      const looks = { viewport: { width: 1024, height: 720 }, locale: 'ko-KR', colorScheme: n % 2 ? 'dark' : 'light', reducedMotion: 'reduce' }
      const contexts = await Promise.all(browsers.map((browser) => browser.newContext(looks)))
      try {
        const errors = []
        const pages = await Promise.all(contexts.map(async (context) => {
          const page = await context.newPage()
          page.setDefaultTimeout(15_000)
          page.on('pageerror', (error) => errors.push(String(error)))
          page.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
          await page.clock.install({ time: NOW })
          return page
        }))
        try {
          await Promise.all(pages.map((page, n) => play(page, servers[n].url, scene)))
          const found = await compare(pages, scene)
          assert.equal(found.length, 0, `${found.length} differences\n${found.slice(0, 40).join('\n')}`)
          assert.deepEqual(errors, [])
        } finally {
          const pictures = process.env.PICTURES
          if (pictures) await mkdir(pictures, { recursive: true })
          if (pictures) await Promise.all(pages.map((page, which) => page.screenshot({ path: join(pictures, `${scene.name.replace(':', '')}-${['edge', 'webkit'][which]}.png`), animations: 'disabled' })))
        }
      } finally {
        await Promise.all(contexts.map((context) => context.close()))
        for (const server of servers) server.close()
      }
    })
  }
})
