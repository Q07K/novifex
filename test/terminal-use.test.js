import assert from 'node:assert/strict'
import test from 'node:test'
import { terminalUse } from '../src/terminal/use.js'

/** A window with terminals that follow a script, and a clock that only goes while somebody waits. */
function desk(programs = {}, own) {
  let time = 0
  const later = []
  const all = []
  const typed = []
  const at = (ms, what) => later.push({ time: time + ms, what })
  function add({ id = `t${all.length + 1}`, folder = 'C:\\a', shell = 'bash', chat = 'a', ready = 0, seen = false, prompt = `${folder.slice(3)} $ ` } = {}) {
    const lines = []
    const one = { id, number: all.length + 1, title: `T${all.length + 1}`, folder, shell, chat, seen, live: undefined }
    all.push(one)
    at(ready, () => {
      lines.push(prompt)
      one.live = {
        name: 'Git Bash', busy: false, ended: null, person: false, lines,
        text: (n) => lines.slice(-n).join('\n').trimEnd(),
        type(text) {
          typed.push([one.number, text])
          const command = text.replace(/\r$/, '')
          lines.push(`${lines.pop() ?? ''}${command}`)
          programs[command]?.({ live: one.live, lines, at })
        },
      }
    })
    return one
  }
  const use = terminalUse({
    list: (chat) => all.filter((one) => one.chat === chat),
    open: async (how) => add({ ...how, ready: 800, prompt: own }).id,
    show: (id) => all.forEach((one) => (one.seen = one.id === id)),
    now: () => time,
    async wait(ms) {
      time += ms
      for (const due of later.filter((one) => one.time <= time).toSorted((a, b) => a.time - b.time)) {
        later.splice(later.indexOf(due), 1)
        due.what()
      }
    },
  })
  return { use, all, add, typed, time: () => time, tick: () => { for (const one of later.splice(0)) one.what() } }
}

const server = ({ live, lines, at }) => {
  live.busy = true
  at(1500, () => lines.push('ready on 5173'))
}
const echo = ({ lines, at }) => at(200, () => lines.push('hi', 'a $ '))

test('a command runs in a terminal of its own, and the next one uses it again', async () => {
  const { use, all, add, typed, tick } = desk({ 'echo hi': echo })
  add({ seen: true })
  tick()
  const said = await use.run('a', { command: 'echo hi', folder: 'C:\\a', shell: 'bash' })
  assert.equal(all.length, 2, 'the terminal of the person stays as it is')
  assert.deepEqual(typed, [[2, 'echo hi\r']])
  assert.match(said, /^Terminal 2: Git Bash, waits for a command\.\na \$ echo hi\nhi\na \$\n\(Also open: terminal 1: /)
  await use.run('a', { command: 'echo hi', folder: 'C:\\a', shell: 'bash' })
  assert.equal(all.length, 2)
  // Another folder needs another one.
  await use.run('a', { command: 'echo hi', folder: 'C:\\b', shell: 'bash' })
  assert.equal(all.length, 3)
})

test('a server goes on running, and the answer has what it said first', async () => {
  const { use, all, time } = desk({ 'npm run dev': server })
  const said = await use.run('a', { command: 'npm run dev', folder: 'C:\\a', shell: 'bash' })
  assert.match(said, /^Terminal 1: Git Bash, a program runs in it\.\na \$ npm run dev\nready on 5173$/)
  assert.ok(time() < 8000, `${time()} ms`)
  // It is busy, so the next command gets a new one.
  await use.run('a', { command: 'npm run dev', folder: 'C:\\a', shell: 'bash' })
  assert.equal(all.length, 2)
})

test('a program that never stops printing does not hold the chat', async () => {
  const { use, time } = desk({
    yes({ live, lines, at }) {
      live.busy = true
      const go = () => (lines.push('y'), at(100, go))
      go()
    },
  })
  await use.run('a', { command: 'yes', folder: 'C:\\a', shell: 'bash' })
  assert.ok(time() < 16_000, `${time()} ms`)
})

test('it types only where it started the program and the person has not typed', async () => {
  const { use, all, add, typed, tick } = desk({ 'npm init': server })
  add({ seen: true })
  tick()
  await assert.rejects(use.type('a', { text: 'y' }), /The user works in terminal 1 themselves/)
  await use.run('a', { command: 'npm init', folder: 'C:\\a', shell: 'bash' })
  await use.type('a', { text: 'y' })
  await use.type('a', { key: 'Ctrl+C' })
  assert.deepEqual(typed.slice(1), [[2, 'y\r'], [2, '\x03']])
  all[1].live.person = true
  await assert.rejects(use.type('a', { text: 'y' }), /The user works in terminal 2/)
  assert.deepEqual(JSON.parse(use.where('a', { terminal: 2 })), { terminal: 2, own: false, may: false, title: 'T2' })
  // The terminal of another chat is not there at all.
  await assert.rejects(use.type('b', { terminal: 2, text: 'y' }), /No terminal is open/)
})

test('a terminal that leaves its window belongs to the person when it comes back', async () => {
  const { use, all, typed } = desk({ 'npm init': server })
  await use.run('a', { command: 'npm init', folder: 'C:\\a', shell: 'bash' })
  assert.deepEqual(JSON.parse(use.where('a', { to: 'type' })), { terminal: 1, own: true, may: true, title: 'T1', line: 'ready on 5173' })
  use.forget(all[0].id)
  assert.equal(JSON.parse(use.where('a', { to: 'type' })).own, false)
  await assert.rejects(use.type('a', { text: 'y' }), /The user works in terminal 1/)
  assert.equal(typed.length, 1)
})

test('a program that stays behind does not hold the terminal', async () => {
  const { use, all } = desk({ build: ({ live, lines, at }) => at(200, () => ((live.busy = true), lines.push('built', 'a $ '))) })
  assert.match(await use.run('a', { command: 'build', folder: 'C:\\a', shell: 'bash' }), /^Terminal 1: Git Bash, waits for a command\./)
  await use.run('a', { command: 'build', folder: 'C:\\a', shell: 'bash' })
  assert.equal(all.length, 1)
})

test('says why a shell did not start', async () => {
  const { use, all } = desk()
  const run = use.run('a', { command: 'ls', folder: 'C:\\gone', shell: 'bash' })
  await Promise.resolve()
  Object.defineProperty(all[0], 'live', { value: { failed: 'C:\\gone is not a folder.', ended: null, text: () => '' } })
  await assert.rejects(run, /The terminal did not start: C:\\gone is not a folder\./)
})

test('a password is never typed', async () => {
  const { use, typed } = desk({
    'sudo ls'({ live, lines }) {
      live.busy = true
      lines.push('[sudo] password for kim: ')
    },
  })
  await use.run('a', { command: 'sudo ls', folder: 'C:\\a', shell: 'bash' })
  await assert.rejects(use.type('a', { text: 'secret' }), /asks for a password/)
  assert.equal(typed.length, 1)
  // It can still be stopped.
  await use.type('a', { key: 'Ctrl+C' })
  assert.equal(typed.length, 2)
})

test('the terminal of the person is read only after their yes', () => {
  const { use, all, add, tick } = desk()
  add({ seen: true })
  add()
  tick()
  all[0].live.lines.push('TOKEN=1')
  assert.equal(JSON.parse(use.where('a', {})).terminal, 1, 'the one they see')
  assert.throws(() => use.look('a', {}), (error) => /were not asked/.test(error.message) && !/TOKEN/.test(error.message))
  assert.throws(() => use.look('a', { allowed: 2 }), /were not asked/)
  assert.match(use.look('a', { allowed: 1 }), /TOKEN=1/)
  assert.throws(() => use.look('a', { terminal: 9 }), /There is no terminal 9\. Open are: terminal 1: .*; terminal 2: /)
})

test('a terminal that was closed or did not start ends the wait', async () => {
  const { use, all } = desk({ 'exit 3': ({ live, at }) => at(300, () => (live.ended = 3)), gone: () => all.splice(0) })
  assert.match(await use.run('a', { command: 'exit 3', folder: 'C:\\a', shell: 'bash' }), /has ended with code 3/)
  await assert.rejects(use.run('a', { command: 'gone', folder: 'C:\\a', shell: 'bash' }), /closed this terminal/)
})

test('after the person has stopped the work, nothing is typed any more', async () => {
  const { use, typed } = desk()
  await assert.rejects(use.run('a', { command: 'node drop.js', folder: 'C:\\a', shell: 'bash' }, AbortSignal.abort()), /stopped the work/)
  assert.deepEqual(typed, [])
})

test('a script that asks something, or another folder, gets the next command a new terminal', async () => {
  const { use, all, typed } = desk({ './ask.sh': ({ lines, at }) => at(200, () => lines.push('Password: ')), 'cd ..': ({ lines, at }) => at(200, () => lines.push('up $ ')) })
  const run = (command) => use.run('a', { command, folder: 'C:\\a', shell: 'bash' })
  assert.match(await run('./ask.sh'), /^Terminal 1: Git Bash, does not show the prompt/)
  await run('cd ..')
  await run('rm -rf build')
  assert.deepEqual(typed.map(([number]) => number), [1, 2, 3])
  assert.equal(all.length, 3)
  await assert.rejects(use.type('a', { terminal: 1, text: 'hunter2' }), /asks for a password/)
})

test('what was meant for a closed terminal does not go to another one', async () => {
  const ask = ({ live, lines }) => ((live.busy = true), lines.push('Sure? '))
  const { use, all, typed } = desk({ destroy: ask, init: ask })
  await use.run('a', { command: 'destroy', folder: 'C:\\a', shell: 'bash' })
  await use.run('a', { command: 'init', folder: 'C:\\a', shell: 'bash' })
  all.pop()
  await assert.rejects(use.type('a', { text: 'y' }), /was closed\. Nothing was typed/)
  assert.equal(typed.length, 2)
})

test('the whole output of a command counts, also when it names the command', async () => {
  const { use } = desk({ ls: ({ lines, at }) => at(200, () => lines.push('README.md', 'tools', 'utils', 'a $ ')), make: ({ lines, at }) => at(200, () => lines.push('a.c:3: error', 'make: *** Error 1', 'a $ ')) })
  assert.match(await use.run('a', { command: 'ls', folder: 'C:\\a', shell: 'bash' }), /\$ ls\nREADME\.md\ntools\nutils\na \$/)
  assert.match(await use.run('a', { command: 'make', folder: 'C:\\a', shell: 'bash' }), /\na \$ make\na\.c:3: error\n/)
})

test('a shell whose prompt does not name its folder is used once, because a command could have left the folder', async () => {
  const { use, all } = desk({ 'echo hi': ({ lines, at }) => at(200, () => lines.push('hi', '> ')) }, '> ')
  await use.run('a', { command: 'echo hi', folder: 'C:\\a', shell: 'bash' })
  await use.run('a', { command: 'echo hi', folder: 'C:\\a', shell: 'bash' })
  assert.equal(all.length, 2)
})
