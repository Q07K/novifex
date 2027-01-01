// A tab that is opened gets the keyboard. Whether the page draws a ring round it depends on what the person used to open it.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { chromium } from 'playwright-core'

const edge = [...['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')), chromium.executablePath()].find(existsSync)
const code = readFileSync(new URL('../src/layout/keyboard.js', import.meta.url), 'utf8').replace("import { nextTick } from 'vue'", 'const nextTick = () => Promise.resolve()')
// As in the app, a click on a tab leaves the keyboard in the message box until the tab takes it.
const PAGE = `<textarea id="keyboard-holder"></textarea><textarea id="message"></textarea>
${['lines', 'slow', 'chat'].map((id) => `<button id="open-${id}" onmousedown="event.preventDefault()" onclick="enter('${id}')">${id}</button>`).join('')}
<div id="view-lines"><section><div id="lines" data-keyboard tabindex="0">lines</div></section></div>
<div id="view-slow"><section aria-busy="true"><div id="slow" data-keyboard tabindex="0">slow</div></section></div>
<div id="view-chat"><section><div data-keyboard><textarea id="chat"></textarea></div></section></div>`

test('a tab opened with the mouse has the keyboard without a ring, until a key is pressed', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 60_000 }, async (t) => {
  const browser = await chromium.launch({ executablePath: edge })
  t.after(() => browser.close())
  const page = await browser.newPage()
  const load = async () => {
    await page.setContent(PAGE)
    await page.addScriptTag({ type: 'module', content: `${code}\nwindow.enter = enter\nwatchKeyboard(() => 'lines')\naddEventListener('keydown', ({ key }) => key === 'F2' && enter('lines'))` })
    await page.waitForFunction(() => window.enter)
  }
  const start = async () => {
    await load()
    await page.locator('#message').click()
    await page.keyboard.type('a')
  }
  const now = () => page.evaluate(() => [document.activeElement.id, document.activeElement.matches(':focus-visible')])

  await load()
  await page.evaluate(() => enter('lines'))
  assert.deepEqual(await now(), ['lines', false], 'before anything was pressed')

  await start()
  await page.locator('#open-lines').click()
  assert.deepEqual(await now(), ['lines', false], 'with the mouse')
  await page.keyboard.press('ArrowDown')
  assert.deepEqual(await now(), ['lines', true], 'then a key')

  await start()
  await page.keyboard.press('F2')
  assert.deepEqual(await now(), ['lines', true], 'with a key')

  await start()
  await page.locator('#open-slow').click()
  assert.equal((await now())[0], 'keyboard-holder')
  await page.evaluate(() => document.querySelector('#view-slow section').removeAttribute('aria-busy'))
  await page.waitForFunction(() => document.activeElement.id === 'slow')
  assert.deepEqual(await now(), ['slow', false], 'with the mouse, after it was read')

  await start()
  await page.locator('#open-chat').click()
  assert.deepEqual(await now(), ['chat', true], 'a text box always shows it')
})
