import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'
import { actionOf, bytesOf, imeKeys, isOfBrowser, isAnswer } from '../src/terminal/keys.js'
import { pathsIn } from '../src/terminal/links.js'
import { endOf, hasPrompt, isAtWork, isWaiting, lastCommand, linesOf } from '../src/terminal/output.js'
import { nameOf } from '../src/terminal/names.js'
import { clean, oneLine, toKeys } from '../src/terminal/paste.js'

test('a pasted text has no control characters and does not run by itself', () => {
  assert.equal(clean('dir\r\n'), 'dir')
  assert.equal(clean('a\r\nb\rc\n\n'), 'a\nb\nc')
  assert.equal(clean('\techo \x1b[201~\x03한글\x07\x9b🙂'), '\techo [201~한글🙂')
  assert.equal(clean('echo \u202egnp.exe'), 'echo gnp.exe')
  assert.equal(toKeys('a\nb', false), 'a\rb')
  assert.equal(toKeys(clean('a\nb\x1b[201~\n'), true), '\x1b[200~a\rb[201~\x1b[201~')
})

test('a shell has the name that people know on their system', () => {
  assert.deepEqual([nameOf('bash', true), nameOf('bash', false)], ['Git Bash', 'Bash'])
  // Every shell that the desktop app may offer.
  for (const place of ['shells.rs', 'unix/shells.rs']) {
    const code = readFileSync(new URL(`../src-tauri/src/terminal/${place}`, import.meta.url), 'utf8').split('#[cfg(test)]')[0]
    const ids = place === 'shells.rs' ? [...code.matchAll(/\(\n\s+"(\w+)",/g)].map(([, id]) => id) : [...code.match(/KNOWN[^=]*= (\[.*\])/)[1].matchAll(/"(\w+)"/g)].map(([, id]) => id)
    assert.ok(ids.length > 3, place)
    for (const id of ids) assert.ok(id === 'fish' || nameOf(id) !== id || id === 'cmd', id)
  }
})

test('several lines become one', () => {
  assert.equal(oneLine('docker run \\\n  -p 80:80 \\\n  web'), 'docker run -p 80:80 web')
  assert.equal(oneLine('Get-Item `\n  a'), 'Get-Item a')
  assert.equal(oneLine('copy a ^\n b'), 'copy a b')
  assert.equal(oneLine('cd C:\\work\\\n\n  dir\n'), 'cd C:\\work\\ dir')
})

/** "Ctrl+Shift+c" as an event, on the Korean keyboard if `key` is given. */
function press(name, key) {
  const parts = name.split('+')
  const code = parts.pop()
  const [ctrlKey, shiftKey, altKey] = ['Ctrl', 'Shift', 'Alt'].map((part) => parts.includes(part))
  const usual = /^Key/.test(code) ? code[3].toLowerCase() : code
  return { code, key: key ?? usual, keyCode: key === 'Process' ? 229 : /^Key/.test(code) ? code.charCodeAt(3) : 1, ctrlKey, shiftKey, altKey, metaKey: false }
}

test('keys go to the shell unless they are ours', () => {
  const all = (names, selected = false, key) => names.split(' ').map((name) => actionOf(press(name, key), selected))
  const same = (names, action, ...more) => assert.deepEqual(new Set(all(names, ...more)), new Set([action]))
  same('Ctrl+KeyC Ctrl+KeyW Ctrl+KeyK Ctrl+KeyN Ctrl+KeyB Ctrl+KeyR Ctrl+KeyP Ctrl+KeyF Ctrl+Digit1 Ctrl+Digit9 F5 F3 Tab Shift+Tab Escape Enter Ctrl+Backslash Ctrl+Slash Ctrl+Alt+KeyV KeyV', 'shell')
  same('Ctrl+Tab Ctrl+Shift+Tab F6 Shift+F6 Ctrl+Shift+KeyT Ctrl+Shift+KeyN Ctrl+Backquote Ctrl+Minus', 'window')
  same('Ctrl+KeyC Ctrl+Shift+KeyC', 'copy', true)
  same('Ctrl+Shift+KeyC', 'copy')
  same('Ctrl+KeyV Ctrl+Shift+KeyV', 'paste')
  same('Ctrl+Shift+KeyF', 'find')
  // The Korean keyboard, with and without the IME.
  for (const key of ['ㅊ', 'Process']) {
    same('Ctrl+KeyC', 'copy', true, key)
    same('Ctrl+KeyV', 'paste', false, key)
    same('Ctrl+Shift+KeyT Ctrl+Backquote', 'window', false, key)
  }
})

test('the browser gets none of the keys it would use itself', () => {
  for (const name of ['Ctrl+KeyR', 'Ctrl+KeyP', 'Ctrl+Shift+KeyR', 'F5', 'F3', 'F12']) assert.ok(isOfBrowser(press(name)), name)
  for (const name of ['KeyA', 'Shift+KeyA', 'Ctrl+Alt+KeyE', 'Enter']) assert.ok(!isOfBrowser(press(name)), name)
})

test('a key of the IME is what the shell knows', () => {
  const bytes = (name) => bytesOf(press(name, 'Process'))
  assert.deepEqual(['Ctrl+KeyC', 'Ctrl+KeyZ', 'Escape', 'Enter', 'Tab', 'Shift+Tab'].map(bytes), ['\x03', '\x1a', '\x1b', '\r', '\t', '\x1b[Z'])
  assert.deepEqual(['KeyC', 'Ctrl+Shift+KeyC', 'Ctrl+Alt+KeyC', 'Alt+Enter', 'Space'].map(bytes), ['', '', '', '', ''])
})

test('a key that ends a Korean letter comes after it, and only once', async () => {
  const sent = []
  const ime = imeKeys()
  const down = (name, key = 'Process') => ime.down(press(name, key), () => sent.push(name))
  const take = async () => (await wait(5), sent.splice(0))

  // Without a letter
  assert.ok(down('Ctrl+KeyC') && down('Escape'))
  assert.deepEqual(await take(), ['Ctrl+KeyC', 'Escape'])
  // The box of xterm sees what these write.
  assert.ok(!down('Enter') && !ime.down(press('KeyC', 'Process'), null))
  assert.deepEqual(await take(), [])

  for (const name of ['Ctrl+KeyC', 'Enter', 'Tab', 'Escape']) {
    ime.begin()
    assert.ok(down(name))
    assert.deepEqual(await take(), [], 'not before the letter')
    ime.end('하')
    assert.deepEqual(sent, [], 'xterm needs a moment, too')
    assert.deepEqual(await take(), [name])
    // The IME sends it again as a real key.
    assert.ok(down(name, 'x'), 'the same press')
    ime.up(press(name))
    assert.ok(!down(name, 'x'), 'the next press')
  }

  // The real key comes at once, and does the work itself.
  ime.begin()
  down('Enter')
  ime.end('끝')
  assert.ok(!down('Enter', 'Enter'))
  assert.deepEqual(await take(), [])

  // Escape gives up a Japanese word, Enter chooses one, and another letter goes on with this one.
  for (const text of ['', '日本']) {
    ime.begin()
    down('Enter')
    ime.end(text)
    assert.deepEqual(await take(), [])
  }
  ime.begin()
  down('Ctrl+KeyC')
  ime.down(press('KeyA', 'Process'), null)
  ime.end('각')
  assert.deepEqual(await take(), [])
})

test('the last command is found by what the shell writes before it', () => {
  const last = (text) => lastCommand(text.split('\n'))
  assert.deepEqual(last('PS C:\\work> npm test\n\n2 passed\n\nPS C:\\work>'), { command: 'npm test', text: '\n2 passed' })
  assert.deepEqual(last('(venv) PS C:\\work> python a.py\nboom\n(venv) PS C:\\work> half typed'), { command: 'python a.py', text: 'boom' })
  assert.deepEqual(last('C:\\Users\\가>dir\n a.txt\n\nC:\\Users\\가>\nC:\\Users\\가>'), { command: 'dir', text: ' a.txt' })
  assert.deepEqual(last('me@pc MINGW64 ~/a (main)\n$ ls\na.txt\n\nme@pc MINGW64 ~/a (main)\n$'), { command: 'ls', text: 'a.txt' })
  assert.deepEqual(last('me@pc:~/a$ ls\na.txt\nme@pc:~/a$ '), { command: 'ls', text: 'a.txt' })
  assert.deepEqual(last('me@mac a % ls\na.txt\nme@mac a % '), { command: 'ls', text: 'a.txt' })
  assert.deepEqual(last('me@pc ~/w/a (main)> ls\na.txt\nme@pc ~/w/a (main)>'), { command: 'ls', text: 'a.txt' })
  // It still runs.
  assert.deepEqual(last('PS C:\\work> ping -t a\nReply 1\nReply 2'), { command: 'ping -t a', text: 'Reply 1\nReply 2' })
  assert.equal(last('Reply 1\nReply 2 > 3'), null)
  assert.equal(last('PS C:\\work>'), null)
})

test('of a long text the end is kept', () => {
  assert.equal(endOf('short', 10), 'short')
  assert.equal(endOf('one\ntwo\nthree\nfour', 12), '[cut]\nthree\nfour')
})

test('finds paths with their line', () => {
  const found = (text) => pathsIn(text).map(({ path, line, start, end }) => [path, line, text.slice(start, end)])
  assert.deepEqual(found('src/a.js:12:5: error'), [['src/a.js', 12, 'src/a.js:12']])
  assert.deepEqual(found('src\\a.cs(12,5): warning'), [['src\\a.cs', 12, 'src\\a.cs(12,5)']])
  assert.deepEqual(found('    at run (C:\\work\\가 나\\b.js:3:1)').slice(-1), [['나\\b.js', 3, '나\\b.js:3']])
  assert.deepEqual(found('    at run (C:\\work\\b.js:3:1)'), [['C:\\work\\b.js', 3, 'C:\\work\\b.js:3']])
  assert.deepEqual(found('  File "C:\\my work\\a.py", line 3, in x'), [['C:\\my work\\a.py', 3, 'C:\\my work\\a.py']])
  assert.deepEqual(found(' --> src/main.rs:7:9'), [['src/main.rs', 7, 'src/main.rs:7']])
  assert.deepEqual(found('see ./README.md, app/[id]/page.js.'), [['./README.md', 0, './README.md'], ['app/[id]/page.js', 0, 'app/[id]/page.js']])
  assert.deepEqual(found('app/(shop)/page.tsx:3:4 (lib/b.ts)'), [['app/(shop)/page.tsx', 3, 'app/(shop)/page.tsx:3'], ['lib/b.ts', 0, 'lib/b.ts']])
  assert.deepEqual(found('Local: http://localhost:5173/ ... 12:30 1.5s -> ok').map(([path]) => path), ['1.5s'])
})

test('what xterm answers a program is not what a person types', () => {
  for (const text of ['\x1b[?1;2c', '\x1b[12;40R', '\x1b[0n', '\x1b[?2004;2$y', '\x1b[I', '\x1b]11;rgb:ff/ff/ff\x1b\\', '\x1bP1$r0m\x1b\\']) assert.equal(isAnswer(text), true, JSON.stringify(text))
  for (const text of ['a', '한', '\r', '\x03', '\x1b', '\x1b[A', '\x1b[1;5C', '\x1b[<0;3;4M', '\x1b[200~ls\x1b[201~', 'c']) assert.equal(isAnswer(text), false, JSON.stringify(text))
})

/**
 * A buffer of xterm, 6 cells wide. A row that begins with "+" goes on with the one before, "·" is a cell without a letter, and the
 * cursor stands in the row that begins with "_".
 */
function buffer(...rows) {
  const baseY = rows.findIndex((row) => row.startsWith('_'))
  rows = rows.map((row) => row.replace(/^_/, ''))
  const lines = rows.map((row) => {
    const cells = row.replace(/^\+/, '').padEnd(6, '·')
    return {
      isWrapped: row.startsWith('+'),
      length: 6,
      getCell: (n) => ({ getChars: () => cells[n].replace('·', '') }),
      translateToString: (trim) => (trim ? cells.replace(/·+$/, '') : cells).replaceAll('·', ' '),
    }
  })
  return { baseY, cursorY: 0, length: lines.length, getLine: (n) => lines[n] }
}

test('reads the lines of a terminal without its width', () => {
  const all = buffer('$ ls', 'a long', '+ line ', '+here', '', 'end', '', '')
  assert.deepEqual(linesOf(all), ['$ ls', 'a long line here', '', 'end'])
  // Whole lines from the end, and the empty ones there do not count.
  assert.deepEqual(linesOf(all, 1), ['end'])
  assert.deepEqual(linesOf(all, 3), ['a long line here', '', 'end'])
  assert.deepEqual(linesOf(buffer('', '')), [])
  // A wide letter that had no room in the last cell. A space that was printed there stays.
  assert.deepEqual(linesOf(buffer('abcde·', '+가')), ['abcde가'])
  assert.deepEqual(linesOf(buffer('abcde ', '+f')), ['abcde f'])
})

test('knows a shell that waits by its last line', () => {
  for (const line of ['PS C:\\work> ', 'C:\\work>', '$', '(venv) me@pc:~$ ', '[me@pc a]$ ', 'me@mac ~ % ', 'me@pc ~> ', '❯ ']) {
    assert.ok(isWaiting(line, false), line)
    // A build server that stays behind has no part in it.
    assert.ok(isWaiting(line, true), line)
  }
  // It was not sent yet, or it is copying.
  assert.equal(isWaiting('PS C:\\work> Copy-Item a b', false), false)
  for (const line of ['50 %', 'me@pc.com sent 50%', '100% done']) assert.equal(isWaiting(line, true), false, line)
  // Nobody knows this prompt.
  assert.deepEqual([isWaiting('~/work main', false), isWaiting('~/work main', true)], [true, false])
})

test('what a shell does itself is noticed by what stands on the screen', () => {
  const works = (...rows) => isAtWork(buffer(...rows), true)
  assert.equal(works('$ ls', '_'), true, 'it was sent and prints nothing')
  assert.equal(works('_$ ls'), false, 'not sent yet')
  assert.equal(works('$ long', '_+er', ''), false, 'not sent yet')
  assert.equal(works('$ ls', 'a.txt', '_$'), false)
  assert.equal(works('$ ls', 'a.txt', '_'), true, 'it prints')
  assert.equal(works('C:\\work>set /p x=name?', '_name?'), true, 'it asks')
  // Of a shell with a prompt that nobody knows, only the programs count.
  assert.equal(isAtWork(buffer('my own prompt', '_'), false), false)
  assert.equal(hasPrompt(['PowerShell', 'my own prompt']), false)
  assert.equal(hasPrompt(['PowerShell', 'PS C:\\work> ls']), true)
})

test('a line without an end holds nobody up', () => {
  const begin = performance.now()
  assert.deepEqual(pathsIn('([.'.repeat(20_000)), [])
  assert.deepEqual(pathsIn(`src/a.js:3 ${'.'.repeat(50_000)}`).map(({ path }) => path), ['src/a.js'])
  assert.ok(performance.now() - begin < 1000)
})
