// Stands in for the real programs in tests and speaks the lines they speak. Each line of a message is one step:
//   say text | think text | write file text | run file | beyond file | both a b | later file | fail text | die | hang | again
//   behind | wakes     a command in the background that goes on, or that ends while the program works
// "beyond" is the same command as "run", but the program asks to run it without its sandbox.
// "run" starts a child that keeps writing to a file until it is stopped or has written "enough" times.
import { spawn } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

const [program, ...options] = process.argv.slice(2)
const home = join(import.meta.dirname, '..')
const trouble = existsSync(join(home, 'trouble')) ? readFileSync(join(home, 'trouble'), 'utf8').trim() : ''
const has = (option) => options.includes(option)
const option = (name) => options.find((o) => o.startsWith(name + '='))?.slice(name.length + 1)
const send = (line) => process.stdout.write(JSON.stringify(line) + '\n')
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const real = (path) => join(process.cwd(), path)

appendFileSync(join(home, 'starts'), JSON.stringify([program, ...options]) + '\n')
if (has('--version')) {
  console.log(program === 'codex' ? 'codex-cli 9.8.7' : '9.8.7 (Claude Code)')
  process.exit(trouble === 'broken' ? 3 : 0)
}
if (options[0] === 'login') {
  console.error(trouble === 'signed out' ? 'Not logged in' : 'Logged in')
  process.exit(trouble === 'signed out' ? 1 : 0)
}
if (options[0] === 'auth') {
  console.log(JSON.stringify({ loggedIn: trouble !== 'signed out' }, null, 2))
  process.exit(trouble === 'signed out' ? 1 : 0)
}
if (trouble === 'rubbish') console.log('Welcome!\nWhat would you like to do today?')
if (trouble === 'dies') {
  console.error('\x1b[31mERROR\x1b[0m the disk is full')
  process.exit(7)
}

const sessions = join(home, 'sessions')
mkdirSync(sessions, { recursive: true })
let session
let count = 0
const heard = () => JSON.parse(readFileSync(join(sessions, session), 'utf8'))
function remember(text) {
  writeFileSync(join(sessions, session), JSON.stringify([...heard(), text]))
}
function begin(old) {
  if (old && !existsSync(join(sessions, old))) return false
  session = old ?? `session-${process.pid}-${++count}`
  if (!old) writeFileSync(join(sessions, session), '[]')
  return true
}

const textOf = (parts) => parts.map((part) => part.text ?? `[${part.type}]`).join('\n')

/** Writes to a file again and again, like a command that takes its time. */
async function command(file) {
  const script = `let n = 0; setInterval(() => { require('fs').appendFileSync(${JSON.stringify(real(file))}, 'x'); if (++n > 400) process.exit() }, 25)`
  const child = spawn(process.execPath, ['-e', script], { stdio: 'ignore' })
  while (!existsSync(real(file))) await wait(20)
  await wait(file.startsWith('long') ? 1e6 : 300)
  child.kill()
}

const queue = []
let working = false
let steered = []
let interrupted = false
let left = []

/** Each program has its own words for the same steps. */
async function work(words, text) {
  working = true
  remember(text)
  const steps = [...text.split('\n'), ...left.splice(0)]
  for (let step = steps.shift(); step !== undefined; step = steps.shift()) {
    if (interrupted) {
      left = [step, ...steps]
      return words.end()
    }
    const [, kind, rest] = /^(\w+) ?(.*)$/s.exec(step) ?? [null, '', '']
    if (kind === 'say') await words.say(rest)
    if (kind === 'think') await words.think(rest)
    if (kind === 'write') await words.write(...rest.split(' '))
    if (kind === 'run') await words.run([rest])
    if (kind === 'beyond') await words.run([rest], true)
    if (kind === 'both') await words.run(rest.split(' '))
    if (kind === 'behind' || kind === 'wakes') await words.behind(kind === 'wakes')
    if (kind === 'again') await words.again()
    if (kind === 'mode') await words.say('mode ' + words.mode())
    if (kind === 'heard') await words.say('heard ' + JSON.stringify(heard()))
    if (kind === 'die') process.exit(5)
    if (kind === 'hang') await wait(1e6)
    if (kind === 'fail') return words.end(rest)
    for (const more of steered.splice(0)) {
      remember(more.text)
      words.took?.(more)
      steps.push(...more.text.split('\n'))
    }
  }
  await words.end()
}

const asked = new Map()
const ask = (id, line) => new Promise((done) => (asked.set(String(id), done), send(line)))
const input = createInterface({ input: process.stdin })
let leave = () => process.exit(0)
input.on('close', () => leave())

if (program === 'codex') {
  let requests = 0
  let turn, policy
  const tell = (method, params) => send({ method, params: { threadId: session, turnId: turn, ...params } })
  const item = (state, item) => tell('item/' + state, { item })
  const usage = () => tell('thread/tokenUsage/updated', { tokenUsage: { last: { totalTokens: 1200 }, modelContextWindow: 9000 } })
  const words = {
    mode: () => `${policy.approvalPolicy} ${policy.sandboxPolicy.type}`,
    async say(text) {
      const id = `msg_${++count}`
      item('started', { type: 'agentMessage', id, text: '' })
      for (const word of text.split(/(?<= )/)) tell('item/agentMessage/delta', { itemId: id, delta: word }), await wait(5)
      item('completed', { type: 'agentMessage', id, text })
    },
    async think(text) {
      const id = `rs_${++count}`
      item('started', { type: 'reasoning', id, summary: [], content: [] })
      tell('item/reasoning/summaryTextDelta', { itemId: id, delta: text })
      item('completed', { type: 'reasoning', id, summary: [text], content: [] })
    },
    async write(path, text) {
      const id = `call_${++count}`
      const change = { type: 'fileChange', id, changes: [{ path: real(path), kind: { type: 'add' }, diff: text + '\n' }] }
      item('started', { ...change, status: 'inProgress' })
      let status = policy.sandboxPolicy.type === 'readOnly' ? 'failed' : 'completed'
      if (policy.approvalPolicy === 'untrusted') {
        const request = { id: requests, method: 'item/fileChange/requestApproval', params: { threadId: session, turnId: turn, itemId: id, reason: null, grantRoot: null } }
        const answer = await ask(requests++, request)
        tell('serverRequest/resolved', { requestId: request.id })
        if (answer.decision !== 'accept') status = 'declined'
      }
      if (status === 'completed') writeFileSync(real(path), text + '\n')
      item('completed', { ...change, status })
      usage()
    },
    async run(files, beyond) {
      const all = files.map((file) => ({ type: 'commandExecution', id: `call_${++count}`, command: `"C:\\Shell\\powershell.exe" -Command 'grow ${file}'`, cwd: process.cwd() }))
      for (const one of all) item('started', { ...one, status: 'inProgress', aggregatedOutput: null, exitCode: null })
      const run = async (one, file) => {
        let answer = { decision: 'accept' }
        if (policy.approvalPolicy === 'untrusted') {
          const id = requests++
          answer = await ask(id, { id, method: 'item/commandExecution/requestApproval', params: { threadId: session, turnId: turn, itemId: one.id, command: one.command, cwd: one.cwd, reason: null, approvalId: beyond ? 'again' : null } })
          tell('serverRequest/resolved', { requestId: id })
        }
        if (answer.decision !== 'accept') return item('completed', { ...one, status: 'declined', aggregatedOutput: null, exitCode: null })
        tell('item/commandExecution/outputDelta', { itemId: one.id, delta: 'growing\r\n' })
        await command(file)
        item('completed', { ...one, status: 'completed', aggregatedOutput: 'growing\r\n', exitCode: 0 })
      }
      await Promise.all(all.map((one, n) => run(one, files[n])))
      usage()
      await wait(100)
    },
    /** It never hears of the end of this command. */
    async behind() {
      item('started', { type: 'commandExecution', id: `call_${++count}`, command: 'serve', cwd: process.cwd(), status: 'inProgress' })
      await wait(20)
      usage()
    },
    async again() {
      tell('error', { willRetry: true, error: { message: 'Reconnecting... 1/5' } })
      await wait(100)
    },
    async end(error) {
      const ended = turn
      turn = undefined
      working = false
      const failed = error && { message: error, codexErrorInfo: { httpConnectionFailed: { httpStatusCode: 401 } } }
      send({ method: 'turn/completed', params: { threadId: session, turn: { id: ended, status: error ? 'failed' : interrupted ? 'interrupted' : 'completed', error: failed ?? null } } })
      interrupted = false
    },
  }
  const answers = {
    initialize: () => ({ userAgent: 'fake' }),
    'account/read': () => ({ account: trouble === 'signed out' ? null : { type: 'apiKey' }, requiresOpenaiAuth: true }),
    'windowsSandbox/readiness': () => ({ status: 'ready' }),
    'thread/start': () => (begin(), trouble === 'newer' ? { conversation: session } : { thread: { id: session } }),
    'thread/resume': ({ threadId }) => begin(threadId) && { thread: { id: session } },
    'turn/start': (params) => {
      policy = params
      turn = `turn_${++count}`
      setImmediate(() => work(words, textOf(params.input)))
      return { turn: { id: turn } }
    },
    'thread/inject_items': () => ({}),
    'turn/interrupt': ({ turnId }) => (interrupted = turnId === turn) && {},
    'turn/steer': ({ expectedTurnId, input }) => expectedTurnId === turn && (steered.push({ text: textOf(input) }), { turnId: turn }),
  }
  input.on('line', (line) => {
    const { id, method, params, result } = JSON.parse(line)
    if (trouble === 'hangs' || trouble === 'rubbish') return
    if (!method) return asked.get(String(id))(result)
    if (id === undefined) return
    const answer = answers[method]?.(params)
    send(answer ? { id, result: answer } : { id, error: { code: -32600, message: 'no rollout found for thread id ' + params.threadId } })
  })
} else {
  let mode = option('--permission-mode')
  let started = false
  const say = (type, content, more) => send({ type, message: { role: type, content: [content] }, parent_tool_use_id: null, session_id: session, ...more })
  const stream = (event) => send({ type: 'stream_event', event, session_id: session, parent_tool_use_id: null })
  const took = ({ text, uuid }) => say('user', { type: 'text', text }, { isReplay: true, uuid })
  // Other versions do not say when they rest.
  const state = (state) => process.env.CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS && trouble !== 'older' && send({ type: 'system', subtype: 'session_state_changed', state, session_id: session })
  const notice = () => send({ type: 'result', subtype: 'success', is_error: false, result: '', num_turns: 0, origin: { kind: 'task-notification' }, session_id: session, modelUsage: {} })
  const behind = () => join(sessions, session + '.behind')
  let woken = false
  const permitted = async (id, tool_name, given) => {
    if (mode !== 'default') return { behavior: 'allow' }
    const request_id = `ask_${++count}`
    return ask(request_id, { type: 'control_request', request_id, request: { subtype: 'can_use_tool', tool_name, input: given, tool_use_id: id } })
  }
  const use = (name, given) => {
    const id = `toolu_${++count}`
    stream({ type: 'content_block_start', index: 0, content_block: { type: 'tool_use', id, name, input: {} } })
    say('assistant', { type: 'tool_use', id, name, input: given })
    return id
  }
  const result = (id, content, is_error) => say('user', { type: 'tool_result', tool_use_id: id, content, is_error })
  const words = {
    mode: () => `${mode} ${option('--tools') ?? 'all'} ${option('--setting-sources') ?? 'every'}`,
    took,
    async say(text) {
      stream({ type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } })
      for (const word of text.split(/(?<= )/)) stream({ type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: word } }), await wait(5)
      say('assistant', { type: 'text', text })
    },
    async think(text) {
      stream({ type: 'content_block_delta', index: 0, delta: { type: 'thinking_delta', thinking: text } })
      say('assistant', { type: 'thinking', thinking: text })
    },
    async write(path, text) {
      const given = { file_path: real(path), content: text + '\n' }
      const id = use('Write', given)
      const answer = await permitted(id, 'Write', given)
      if (answer.behavior !== 'allow') return result(id, answer.message, true)
      writeFileSync(real(path), answer.updatedInput?.content ?? given.content)
      result(id, 'File created successfully')
    },
    async run(files, beyond) {
      const all = files.map((file) => [file, use('Bash', { command: 'grow ' + file })])
      for (const [file, id] of all) {
        const answer = await permitted(id, 'Bash', { command: 'grow ' + file, ...(beyond && { dangerouslyDisableSandbox: true }) })
        if (answer.behavior !== 'allow') {
          result(id, answer.message, true)
          continue
        }
        await command(file)
        result(id, 'growing')
      }
    },
    async behind(ends) {
      const id = use('Bash', { command: 'serve', run_in_background: true })
      const tasks = [{ task_id: 'b1', task_type: 'local_bash' }]
      send({ type: 'system', subtype: 'background_tasks_changed', tasks, session_id: session })
      say('user', { type: 'tool_result', tool_use_id: id, content: 'Command running in background with ID: b1. You will be notified when it completes.' }, { tool_use_result: { stdout: '', backgroundTaskId: 'b1' } })
      if (!ends) {
        writeFileSync(behind(), '')
        // It waits for its command, and the end of the command wakes it up.
        leave = () => setTimeout(() => (writeFileSync(real('unseen.txt'), ''), process.exit(0)), 300)
        return
      }
      send({ type: 'system', subtype: 'background_tasks_changed', tasks: [], session_id: session })
      woken = true
    },
    async again() {
      send({ type: 'system', subtype: 'api_retry', attempt: 2, error_status: 529, session_id: session })
      await wait(100)
    },
    async end(error) {
      stream({ type: 'message_delta', delta: {}, usage: { input_tokens: 1000, output_tokens: 200 } })
      if (error) say('assistant', { type: 'text', text: error }, { error: 'billing_error' })
      send({ type: 'result', subtype: 'success', is_error: !!error, result: error ?? '', session_id: session, modelUsage: { fake: { contextWindow: 9000 } } })
      if (error) process.exit(1)
      if (woken) {
        woken = false
        await wait(30)
        await words.say('The command has ended.')
        notice()
      }
      working = false
      if (queue.length) turn(queue.shift())
      else state('idle')
    },
  }
  const turn = async (message) => {
    const { text } = message
    if (!started) {
      started = true
      const old = option('--resume')
      if (!begin(old)) {
        send({ type: 'result', subtype: 'error_during_execution', is_error: true, errors: ['No conversation found with session ID: ' + old], session_id: 'x' })
        process.exit(1)
      }
      state('running')
      if (existsSync(behind())) {
        // It says first that the command of the last time has ended.
        rmSync(behind())
        working = true
        send({ type: 'system', subtype: 'init', session_id: session, model: 'fake' })
        notice()
        if (trouble === 'deaf') process.exit(0)
        await wait(150)
      }
    }
    send(trouble === 'newer' ? { kind: 'hello' } : { type: 'system', subtype: 'init', session_id: session, model: 'fake' })
    if (trouble === 'signed out') {
      say('assistant', { type: 'text', text: 'Not logged in' }, { error: 'authentication_failed' })
      send({ type: 'result', subtype: 'success', is_error: true, result: 'Not logged in', session_id: session })
      process.exit(1)
    }
    took(message)
    work(words, text)
  }
  input.on('line', (line) => {
    const { type, message, uuid, response, request, request_id } = JSON.parse(line)
    if (trouble === 'hangs' || trouble === 'rubbish') return
    if (type === 'control_response') return asked.get(response.request_id)(response.response)
    if (type === 'control_request') {
      mode = request.mode
      return send({ type: 'control_response', response: { subtype: 'success', request_id, response: { mode } } })
    }
    const text = textOf(message.content)
    const isLate = text.startsWith('late ')
    const heard = { text: isLate ? text.slice(5) : text, uuid }
    if (!working) turn(heard)
    else (isLate ? queue : steered).push(heard)
  })
}
