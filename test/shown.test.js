import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { existsSync } from 'node:fs'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { setTimeout as sleep } from 'node:timers/promises'
import { commandsIn, drawnAs, fit, isPage, pathIn, pictureIn, svgIn } from '../src/chat/shown.js'

const file = (path) => readFile(new URL(`../${path}`, import.meta.url), 'utf8')

test('what could be the path of a file, with its line', () => {
  const all = {
    'src/a.js': ['src/a.js', 0],
    'a.js:12': ['a.js', 12],
    'a.js:12:5': ['a.js', 12],
    'src/a.js:12-18': ['src/a.js', 12],
    'src/a.js#L12': ['src/a.js', 12],
    'src/a.js#L12-L18': ['src/a.js', 12],
    './x': ['./x', 0],
    'C:\\work\\a.js:3': ['C:\\work\\a.js', 3],
    'C:/work/a.js': ['C:/work/a.js', 0],
    'file:///C:/work/my%20file.js': ['C:/work/my file.js', 0],
    'app/[id]/(shop)/page.js': ['app/[id]/(shop)/page.js', 0],
    '문서/브랜드 색.svg': ['문서/브랜드 색.svg', 0],
    Dockerfile: ['Dockerfile', 0],
    LICENSE: ['LICENSE', 0],
  }
  for (const [text, [path, line]] of Object.entries(all)) assert.deepEqual(pathIn(text), { path, line }, text)
  // Two slashes at the start lead to another computer.
  for (const text of ['', ' ', 'word', 'npm', 'https://example.com/a.js', '//server/a.js', '\\\\server\\share\\a.js', 'file://server/a.js', 'a|b.js', 'a.js\nb.js', '*.js', '"a.js"', 'key: a.js', 'C:', '#L12', `${'a/'.repeat(300)}b.js`]) assert.equal(pathIn(text), null, text)
})

test('where a picture comes from', () => {
  assert.deepEqual(pictureIn('brand.svg'), { path: 'brand.svg' })
  assert.deepEqual(pictureIn('out/%EB%B8%8C%EB%9E%9C%EB%93%9C%20a.png'), { path: 'out/브랜드 a.png' })
  assert.deepEqual(pictureIn('100%.png'), { path: '100%.png' })
  assert.deepEqual(pictureIn('https://example.com/a.png?x=1'), { web: 'https://example.com/a.png?x=1' })
  assert.deepEqual(pictureIn('//example.com/a.png'), { web: 'https://example.com/a.png' })
  assert.deepEqual(pictureIn('data:image/png;base64,AAAA'), { data: 'data:image/png;base64,AAAA' })
  assert.deepEqual(pictureIn(`data:image/png;base64,${'A'.repeat(3 << 20)}`), { problem: 'pictureLarge' })
  for (const href of ['javascript:alert(1)', 'data:text/html,<b>', 'data:image/png,x\n', 'blob:https://example.com/1', '\\\\server\\share\\a.png', '']) assert.equal(pictureIn(href), null, href)
})

test('the text of an SVG in an address', () => {
  const svg = '<svg><text>색 100%</text></svg>'
  assert.equal(svgIn(`data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`), svg)
  assert.equal(svgIn(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`), svg)
  assert.equal(svgIn('data:image/svg+xml,<svg/>'), '<svg/>')
  assert.equal(svgIn('data:image/png;base64,AAAA'), '')
})

test('which blocks of code can be drawn', () => {
  const svg = '<svg viewBox="0 0 1 1"><rect/></svg>'
  for (const language of ['svg', 'SVG', 'xml', 'html', '']) assert.equal(drawnAs(language, svg), 'svg', language)
  assert.equal(drawnAs('xml', `<?xml version="1.0"?>\n<!-- a -->\n${svg}\n`), 'svg')
  assert.equal(drawnAs('svg', 'broken'), 'svg')
  assert.equal(drawnAs('xml', '<a/>'), '')
  assert.equal(drawnAs('js', svg), '')
  assert.equal(drawnAs('mermaid', 'graph TD'), 'mermaid')
  assert.equal(drawnAs('html', '<b>x</b>'), 'html')
  assert.equal(drawnAs('html', `<p>a</p>${svg}`), 'html')
  // Many comments must not take forever.
  const comments = '<!-- a -->\n'.repeat(5000)
  assert.equal(drawnAs('html', `${comments}<div>x</div>`), 'html')
  assert.equal(drawnAs('html', `<!-- a --><p>x</p>${comments}<p>y</p>`), 'html')
  assert.equal(drawnAs('html', `${comments}${svg}`), 'svg')
  for (const page of ['<!DOCTYPE html><p>x', '<html><body>', '<div>x</div><style>a{}</style>']) assert.ok(isPage(page), page)
  assert.ok(!isPage('<div>x</div>'))
})

test('a command is taken without what the shell prints', () => {
  assert.equal(commandsIn('npm i\nnpm test\n'), 'npm i\nnpm test')
  assert.equal(commandsIn('$ npm i\nadded 3 packages\n$ npm test\n'), 'npm i\nnpm test')
  assert.equal(commandsIn('PS C:\\work> dir\n a.js'), 'dir')
  assert.equal(commandsIn('C:\\work>dir /b\na.js'), 'dir /b')
  assert.equal(commandsIn('PS> npm test\nok'), 'npm test')
  assert.equal(commandsIn('C:\\work>dir C:\\\na.js'), 'dir C:\\')
  // A command of more than one line.
  assert.equal(commandsIn('$ docker run \\\n  -p 80:80 \\\n  web\nstarted'), 'docker run \\\n  -p 80:80 \\\n  web')
  assert.equal(commandsIn('PS> npm test `\n>> --watch\nok'), 'npm test `\n--watch')
  assert.equal(commandsIn('$ cat <<EOF > a.txt\nhello\nEOF\n$ ls\na.txt'), 'cat <<EOF > a.txt\nhello\nEOF\nls')
  assert.equal(commandsIn('echo $HOME > a.txt'), 'echo $HOME > a.txt')
})

test('a picture is made smaller and never larger', () => {
  assert.deepEqual(fit(960, 360, 480, 360), { width: 480, height: 180 })
  assert.deepEqual(fit(100, 720, 480, 360), { width: 50, height: 360 })
  assert.deepEqual(fit(16, 16, 480, 360), { width: 16, height: 16 })
  assert.deepEqual(fit(100000, 1, 480, 360), { width: 480, height: 1 })
})

// Text of a model, a file or a program goes into the page as text, as numbers or as the address of an <img>.
test('nothing in the chat turns text into a page', async () => {
  const names = (await readdir(new URL('../src/chat/', import.meta.url))).filter((name) => /\.(vue|js)$/.test(name))
  for (const name of names) assert.doesNotMatch(await file(`src/chat/${name}`), /v-html|innerHTML|insertAdjacentHTML|<(iframe|object|embed)\b/i, name)
})

const edge = ['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')).find(existsSync)

/** Runs `work` in a real browser, with svg.js of the app. Gives what it returned and the hosts that the browser thought of. */
async function inBrowser(work, given) {
  const folder = await mkdtemp(join(tmpdir(), 'novifex-shown-'))
  const page = `<!doctype html><pre id="out"></pre><img src="/wait" alt=""><script type="module">
    import { drawing } from '/svg.js'
    out.textContent = JSON.stringify(await (${work})(drawing, ${JSON.stringify(given).replaceAll('<', '\\u003c')}))
    fetch('/done')
  </script>`
  let done
  const wrote = new Promise((yes) => (done = yes))
  const server = createServer(async ({ url }, response) => {
    // Edge prints the page and ends when everything is loaded. So this picture comes only when the result is written, which
    // takes a slow computer long, and not before the browser had some time to reach out.
    if (url === '/wait') {
      await Promise.all([sleep(4000), Promise.race([wrote, sleep(60_000, null, { ref: false })])])
      return void response.end()
    }
    if (url === '/done') done()
    if (url === '/svg.js') return void response.setHeader('content-type', 'text/javascript').end(await file('src/chat/svg.js'))
    response.setHeader('content-type', 'text/html').end(url === '/' ? page : '')
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  try {
    const log = join(folder, 'net.json')
    const flags = ['--headless=new', '--no-first-run', '--no-proxy-server', `--user-data-dir=${join(folder, 'profile')}`, `--log-net-log=${log}`, '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1', '--dump-dom', `http://127.0.0.1:${server.address().port}/`]
    const html = await new Promise((done, fail) => execFile(edge, flags, { windowsHide: true, maxBuffer: 1 << 26 }, (error, out) => (error ? fail(error) : done(out))))
    const names = [...new Set((await readFile(log, 'utf8')).match(/[\w-]+\.leak\.test/g))]
    return { found: JSON.parse(/<pre id="out">(.*?)<\/pre>/s.exec(html)[1].replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&')), names }
  } finally {
    server.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {})
  }
}

const NS = 'xmlns="http://www.w3.org/2000/svg"'
const bomb = (levels) => {
  const groups = Array.from({ length: levels }, (_, n) => `<g id="a${n + 1}">${`<use href="#a${n}"/>`.repeat(10)}</g>`)
  return `<svg ${NS} width="9" height="9"><defs><rect id="a0" width="1" height="1"/>${groups.join('')}</defs><use href="#a${levels}"/></svg>`
}

/** Ways to repeat a thing ten times on each level that are easy to miss. `way` is how one level names the next. */
const layered = (way, { kind = 'mask', before = '', after = '' } = {}) => {
  const levels = Array.from({ length: 8 }, (_, n) => `<${kind} id="m${n}">${`<rect width="9" height="9" ${way(`m${n + 1}`)}/>`.repeat(10)}</${kind}>`)
  return `<svg ${NS} width="9" height="9">${before}<defs>${levels.join('')}</defs>${after}<rect width="9" height="9" ${way('m0')}/></svg>`
}
const hidden = {
  // The browser takes the first of two with one id.
  twice: layered((id) => `mask="url(#${id})"`, { after: Array.from({ length: 8 }, (_, n) => `<g id="m${n}"/>`).join('') }),
  escaped: layered((id) => `style="mask:u\\72l(#${id})"`),
  encoded: layered((id) => `mask="url(#%6d${id.slice(1)})"`),
  space: layered((id) => `mask="url(#${id} )"`),
  variable: layered((id) => `style="--x:url(#${id});mask:var(--x)"`),
  rule: layered((id) => `class="${id}"`, { before: `<style>${Array.from({ length: 9 }, (_, n) => `@media all { .m${n} { mask: url("#m${n}") } }`).join('')}</style>` }),
  corners: `<svg ${NS} width="9" height="9"><defs>${Array.from({ length: 6 }, (_, n) => `<marker id="m${n}"><path d="M0 0${' L1 1'.repeat(20)}" marker-mid="url(#m${n + 1})"/></marker>`).join('')}</defs><path d="M0 0${' L1 1'.repeat(20)}" marker-mid="url(#m0)"/></svg>`,
  many: `<svg ${NS} width="9" height="9"><style>${'*{fill:url(#a)}'.repeat(3000)}</style>${'<g/>'.repeat(10_000)}</svg>`,
}

test('an SVG is drawn if it can be, and does nothing else', { skip: !edge && 'needs Microsoft Edge', timeout: 120_000 }, async () => {
  const given = {
    good: `<svg ${NS} width="40" height="20"><rect width="5" height="5"/></svg>`,
    bare: '<svg viewBox="0 0 800 400"><use xlink:href="#a"/><text>a&nbsp;b</text></svg>',
    part: `<svg ${NS} width="100" viewBox="0 0 800 400"/>`,
    percent: `<svg ${NS} width="100%" height="100%" viewBox="0 0 30 20"/>`,
    none: `<svg ${NS}/>`,
    huge: `<svg ${NS} width="1000000" height="500000"><rect width="5" height="5"/></svg>`,
    loop: `<svg ${NS} width="9" height="9"><g id="a"><use href="#a"/></g></svg>`,
    wrong: `<svg ${NS}>\n<rect>\n</svg>`,
    other: '<a/>',
    deep: `<svg ${NS} width="9" height="9">${Array.from({ length: 20_000 }, (_, n) => `<g id="g${n}"><use href="#g${n + 1}"/></g>`).join('')}</svg>`,
    bomb: bomb(9),
    patterns: `<svg ${NS} width="9" height="9"><defs>${Array.from({ length: 9 }, (_, n) => `<pattern id="p${n}" width="1" height="1">${`<rect style="fill:url(#p${n + 1})"/>`.repeat(10)}</pattern>`).join('')}</defs><rect fill="url('#p0')"/></svg>`,
    classes: `<svg ${NS} width="9" height="9"><style>${Array.from({ length: 9 }, (_, n) => `.c${n} { fill: url(#p${n + 1}) }`).join(' ')}</style><defs>${Array.from({ length: 9 }, (_, n) => `<pattern id="p${n + 1}" width="1" height="1">${`<rect class="c${n + 1}"/>`.repeat(10)}</pattern>`).join('')}</defs><rect class="c0"/></svg>`,
    nested: `<svg ${NS} width="9" height="9"><image href="data:image/svg+xml;base64,${btoa(bomb(9))}"/></svg>`,
    styled: `<svg ${NS} width="9" height="9"><style>.a { fill: url(#p) } @media print { rect { fill: red } } ::nothing { fill: url(#p) }</style><pattern id="p" width="1" height="1"/><rect class="a"/></svg>`,
    // What programs for drawing write must stay.
    font: `<svg ${NS} width="9" height="9"><style>@font-face { font-family: a; src: url(data:font/woff2;base64,${'A'.repeat(4000)}) } text { font-family: a; -inkscape-font-specification: 'a' }</style><text>x</text></svg>`,
    long: `<svg ${NS} width="9" height="9"><style>${'a '.repeat(40_000)}</style></svg>`,
    ...hidden,
    hostile: `<svg ${NS} width="40" height="20" onload="top.hit = 1">
      <script>top.hit = 2; fetch('http://script.leak.test/')</script>
      <style>@import url(http://import.leak.test/a.css); rect { fill: url(http://fill.leak.test/a.svg#b); }</style>
      <image href="http://image.leak.test/a.png" width="9" height="9" onerror="top.hit = 3"/><use href="http://use.leak.test/a.svg#b"/>
      <foreignObject width="9" height="9"><iframe xmlns="http://www.w3.org/1999/xhtml" src="http://frame.leak.test/"/><img xmlns="http://www.w3.org/1999/xhtml" src="http://img.leak.test/a.png"/></foreignObject>
      <a href="http://link.leak.test/"><rect width="40" height="20"/></a></svg>`,
  }
  const work = async (drawing, given) => {
    const all = {}
    for (const [name, text] of Object.entries(given)) {
      const { text: whole, ...rest } = drawing(text)
      const image = new Image()
      image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(whole ?? '')}`
      if (whole) document.body.append(image)
      all[name] = { ...rest, drawn: Boolean(whole) && (await image.decode().then(() => true, () => false)) }
      image.click()
    }
    await new Promise((done) => setTimeout(done, 1000))
    return { ...all, hit: globalThis.hit ?? 0 }
  }
  const { found, names } = await inBrowser(work, given)
  const drawn = (width, height) => ({ width, height, drawn: true })
  assert.deepEqual(found.good, drawn(40, 20))
  assert.deepEqual(found.bare, drawn(800, 400))
  assert.deepEqual(found.part, drawn(100, 50))
  assert.deepEqual(found.percent, drawn(30, 20))
  assert.deepEqual(found.none, drawn(300, 150))
  assert.deepEqual(found.huge, drawn(1_000_000, 500_000))
  assert.deepEqual(found.loop, drawn(9, 9))
  assert.deepEqual(found.wrong, { problem: 'svgLine', line: 3, drawn: false })
  assert.equal(found.other.problem, 'svgWrong')
  assert.equal(found.bomb.problem, 'svgHeavy')
  assert.equal(found.deep.problem, 'svgHeavy')
  for (const name of ['patterns', 'classes', 'nested', ...Object.keys(hidden)]) assert.equal(found[name].problem, 'svgHeavy', name)
  for (const name of ['styled', 'font', 'long']) assert.deepEqual(found[name], drawn(9, 9), name)
  assert.deepEqual(found.hostile, drawn(40, 20))
  assert.equal(found.hit, 0)
  assert.deepEqual(names, [])

  // Control: as a part of the page, the same drawing does reach out, and this test sees it.
  const open = async (_, text) => {
    document.body.insertAdjacentHTML('beforeend', text)
    await new Promise((done) => setTimeout(done, 1000))
    return { hit: globalThis.hit ?? 0 }
  }
  const control = await inBrowser(open, given.hostile)
  assert.equal(control.found.hit, 3)
  for (const name of ['image', 'import', 'frame']) assert.ok(control.names.includes(`${name}.leak.test`), name)
})
