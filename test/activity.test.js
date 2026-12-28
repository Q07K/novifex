// The list behind the Activity button, with more in it than fits.
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'
import { build } from 'vite'
import { SCENES, serve } from '../scripts/scenes.mjs'

const edge = [...['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')), chromium.executablePath()].find(existsSync)

/** Runs in the page. What scrolls, and whether the panel and its last task can be seen. */
function look() {
  const panel = document.querySelector('.activity-panel')
  const scrolls = [panel, ...panel.querySelectorAll('*')].filter((one) => getComputedStyle(one).overflowY === 'auto' && one.scrollHeight > one.clientHeight).map(({ className }) => className)
  panel.scrollTop = panel.scrollHeight
  const { bottom } = panel.getBoundingClientRect()
  return { scrolls, inside: bottom <= innerHeight, last: [...panel.querySelectorAll('li')].at(-1).getBoundingClientRect().bottom <= bottom }
}

test('a long list of activity has one scroll bar and stays in the window', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 120_000 }, async (t) => {
  const folder = await mkdtemp(join(tmpdir(), 'novifex-activity-'))
  t.after(() => rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }))
  const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
  await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
  const scene = structuredClone(SCENES.find(({ name }) => name === 'a helper at work'))
  scene.views.me.todo = Array.from({ length: 30 }, (_, n) => ({ text: `할 일 ${n + 1}`, state: n < 28 ? 'done' : 'open' }))
  const server = await serve(folder, scene)
  t.after(() => server.close())
  const browser = await chromium.launch({ executablePath: edge })
  t.after(() => browser.close())
  const page = await browser.newPage({ locale: 'ko' })
  await page.goto(server.url)
  await page.getByRole('treeitem', { name: '로그인 만료 고치기' }).click()
  await page.locator('.activity').click()
  for (const height of [720, 380]) {
    await page.setViewportSize({ width: 1024, height })
    assert.deepEqual(await page.evaluate(look), { scrolls: ['activity-panel'], inside: true, last: true }, `${height} high`)
  }
})
