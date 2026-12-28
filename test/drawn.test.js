import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import { webkit } from 'playwright-core'
import { heldIn, keyFrom } from '../src/browser/drawn.js'

const event = (more) => ({ type: 'keydown', key: 'a', code: 'KeyA', keyCode: 65, location: 0, repeat: false, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, ...more })

test('what was held is counted as the protocol does', () => {
  assert.equal(heldIn(event()), 0)
  assert.equal(heldIn(event({ altKey: true, shiftKey: true })), 9)
  assert.equal(heldIn(event({ ctrlKey: true, metaKey: true })), 6)
})

test('a key brings its letter, and a command brings none', () => {
  const brings = (more, isMac) => {
    const { type, text, commands } = keyFrom(event(more), isMac)
    return [type, text, commands?.[0]]
  }
  assert.deepEqual(brings({}), ['keyDown', 'a', undefined])
  assert.deepEqual(brings({ key: 'Enter' }), ['keyDown', '\r', undefined])
  assert.deepEqual(brings({ key: 'ArrowUp' }), ['rawKeyDown', undefined, undefined])
  assert.deepEqual(brings({ ctrlKey: true }), ['rawKeyDown', undefined, undefined])
  assert.deepEqual(brings({ type: 'keyup' }), ['keyUp', undefined, undefined])
  // Many keyboards of Europe type "@" with a key that counts as Ctrl and Alt.
  assert.deepEqual(brings({ key: '@', ctrlKey: true, altKey: true, getModifierState: () => true }), ['keyDown', '@', undefined])
  // On a Mac, Option types letters, and the menu does what Command stands for.
  assert.deepEqual(brings({ key: 'å', altKey: true }, true), ['keyDown', 'å', undefined])
  assert.deepEqual(brings({ metaKey: true }, true), ['rawKeyDown', undefined, 'selectAll'])
})

const lacking = !existsSync(webkit.executablePath()) && 'NOT CHECKED: needs WebKit, get it with "npx playwright-core install webkit"'

test('a drawn page in WebKit', { skip: process.env.BOTH_ENGINES !== '1' && lacking, timeout: 60_000 }, async (t) => {
  const browser = await webkit.launch()
  t.after(() => browser.close())
  const page = await browser.newPage()
  const code = await readFile(new URL('../src/browser/drawn.js', import.meta.url), 'utf8')
  await page.route('http://app.test/**', (route) => {
    const isCode = route.request().url().endsWith('.js')
    route.fulfill({ contentType: isCode ? 'text/javascript' : 'text/html', body: isCode ? code : '<style>.drawn-page { position: relative; height: 200px }</style><input id="before"><button>menu</button><main></main><input id="after">' })
  })
  await page.goto('http://app.test/')
  await page.evaluate(async () => {
    const { drawnPage } = await import('/drawn.js')
    window.sent = []
    window.has = true
    window.drawn = drawnPage({
      send: (method, params) => sent.push([method.slice(6), params.type ?? params.text, params]),
      ask: async () => ({ result: { value: has } }),
      picture: () => (window.asked = (window.asked ?? 0) + 1) && Promise.reject(Error('closed')),
      keeps: ({ key }) => key === 'Escape',
      left: (back) => sent.push(['left', back]),
      isMac: false,
    })
    document.querySelector('main').append(drawn.box)
  })
  const sent = () => page.evaluate(() => sent.splice(0).map(([what, type, params]) => [what, type, params?.key ?? params?.deltaY ?? params?.x].filter((part) => part !== undefined).join(' ')))
  const settled = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done))))

  await t.test('the Tab key goes in and through it, but no other way to the focus counts as one', async () => {
    await page.focus('#before')
    await page.evaluate(() => drawn.focus())
    assert.deepEqual(await sent(), [])
    await page.keyboard.press('Tab')
    assert.deepEqual(await sent(), ['dispatchKeyEvent rawKeyDown Tab', 'dispatchKeyEvent keyUp Tab'])
    await page.evaluate(() => (has = false))
    // WebKitGTK gives this key no name.
    await page.evaluate(() => drawn.field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Unidentified', code: 'Tab', shiftKey: true, bubbles: true, cancelable: true })))
    await settled()
    assert.deepEqual(await sent(), ['dispatchKeyEvent rawKeyDown Tab', 'dispatchKeyEvent keyUp Tab', 'left true'])
  })

  await t.test('keys go to the page, except those that are ours', async () => {
    await page.evaluate(() => drawn.focus())
    await page.keyboard.press('Escape')
    assert.deepEqual(await sent(), [])
    await page.keyboard.press('b')
    assert.deepEqual(await sent(), ['dispatchKeyEvent keyDown b', 'dispatchKeyEvent keyUp b'])
    assert.equal(await page.evaluate(() => drawn.field.value), '')
  })

  await t.test('between two pictures, the last place and the whole way of the wheel count', async () => {
    await page.evaluate(() => {
      const { left: clientX, top: clientY } = drawn.box.getBoundingClientRect()
      for (const n of [1, 2, 3]) drawn.box.dispatchEvent(new MouseEvent('mousemove', { clientX: clientX + n, clientY }))
      for (const deltaY of [10, 20]) drawn.box.dispatchEvent(new WheelEvent('wheel', { clientX, clientY, deltaY, cancelable: true }))
    })
    await settled()
    assert.deepEqual(await sent(), ['dispatchMouseEvent mouseMoved 3', 'dispatchMouseEvent mouseWheel 30'])
  })

  await t.test('nobody asks for pictures of a page that was closed', async () => {
    await page.evaluate(() => drawn.begin())
    assert.equal(await page.evaluate(() => asked), 1)
  })
})
