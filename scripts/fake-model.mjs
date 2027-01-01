// A model server for tests: an OpenAI-compatible API whose "model" does what the message says.
//
//   node scripts/fake-model.mjs [port] [pictures]        (default 18999; use http://127.0.0.1:18999/v1 as the address)
//
// "pictures" is what it does with them: "yes" and "no" are also told in the list of models, "refuse" is an error that
// nobody was told of. Without it, it takes them and tells nothing.
//
// Each line of the person's message is one step, and each step is one reply:
//   call read {"path":"a.txt"}      asks for a tool; several calls on one line are parted by " && "
//   say Some *markdown*             writes this (\n makes a new line)
//   think Some thoughts             comes before the next step's text
//   slow 200                        waits this many ms before each word of the next step, also inside a call
//   fail 500 Some words             answers with this status
//   silent                          never answers
//   picture                         writes which pictures came with the request
// It guesses the next message of the person with the same words every time.
// Any other message gets a sample with a heading, a list, a table and code. After the last step it says "Done."
import { createServer } from 'node:http'
import { pathToFileURL } from 'node:url'

const SAMPLE = `Here is what I found.

## The cause

The session ends **too early**, because \`ttl\` is in seconds:

1. \`createSession\` adds seconds to milliseconds.
2. The check compares it with \`Date.now()\`.

| File | Change |
| --- | --- |
| src/session.ts | multiply by 1000 |
| test/session.test.ts | new test |

\`\`\`ts
export function createSession(user: string, ttl: number) {
  return { user, expires: Date.now() + ttl * 1000 }
}
\`\`\`

세션 만료 시간을 초 단위로 더하고 있었습니다. 밀리초로 고치고 테스트하겠습니다.`

const partsOf = ({ content }) => (Array.isArray(content) ? content : [{ text: content ?? '' }])
/** What a hook says to the model can stand next to the words of the person. */
const HOOKS = /\s*\[Hook of the plugin [^\]]*\]\n[^]*?\n\[end of the hook\]\s*/g
/** Without the line of the app that stands for a picture, and without its reminders next to pictures. */
const text = (message) => partsOf(message).map((part) => part.text ?? '').filter((part, _, all) => all.length === 1 || !part.startsWith('[')).join('').replaceAll(HOOKS, '').replaceAll(/\[The user added a picture[^\]]*\]\s*/g, '')
const picturesIn = (messages) => messages.flatMap(partsOf).flatMap((part) => part.image_url?.url ?? [])
const nameOf = (url) => `${/^data:([^;]*)/.exec(url)?.[1]} (${Math.ceil((url.length * 3) / 4 / 1024)} KB)`
const words = (value) => value.match(/\s*\S+\s*/g) ?? []
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

function stepFor(messages) {
  if (text(messages.at(-1)).includes('Guess the next message of the person')) return { say: '테스트도 돌려 줘' }
  // Reminders of the app come in brackets and are not the person's words.
  const last = messages.findLastIndex((m) => m.role === 'user' && text(m) && !text(m).startsWith('['))
  const lines = text(messages[last] ?? {}).split('\n').map((line) => line.trim()).filter(Boolean)
  if (!lines.some((line) => /^((call|say|think|slow|fail) |(picture|silent)$)/.test(line))) lines.splice(0, lines.length, `say ${SAMPLE.replaceAll('\n', '\\n')}`)
  const steps = []
  let extra = {}
  for (const line of lines) {
    const [, verb, rest] = /^(\S+)\s*(.*)$/.exec(line)
    if (verb === 'think') extra.think = rest
    else if (verb === 'slow') extra.slow = Number(rest)
    else if (verb === 'silent') steps.push({ silent: true })
    else if (verb === 'picture') steps.push({ say: `I got these pictures: ${picturesIn(messages).map(nameOf).join(', ') || 'none'}.` })
    else if (['call', 'say', 'fail'].includes(verb)) {
      steps.push({ ...extra, [verb]: rest })
      extra = {}
    }
  }
  const replies = messages.slice(last + 1).filter((m) => m.role === 'assistant').length
  return steps[replies] ?? { say: 'Done.' }
}

export function fakeModel(port = 0, { window = 32768, pictures = '' } = {}) {
  const requests = []
  let calls = 0
  const told = { yes: ['text', 'image'], no: ['text'] }[pictures]
  const model = { id: 'fake-model', object: 'model', max_model_len: window, architecture: told && { input_modalities: told } }
  const server = createServer(async (request, response) => {
    const json = (status, value) => response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(value))
    if (request.url.endsWith('/models')) return json(200, { object: 'list', data: [model] })
    if (!request.url.endsWith('/chat/completions')) return json(404, { error: { message: 'Not found' } })
    let body = ''
    for await (const part of request) body += part
    const asked = JSON.parse(body)
    requests.push(asked)
    const shown = picturesIn(asked.messages)
    if (shown.length && ['no', 'refuse'].includes(pictures)) return json(500, { error: { message: 'image input is not supported by this model' } })
    const step = stepFor(asked.messages)
    if (step.silent) return
    if (step.fail) return json(Number(step.fail.split(' ')[0]), { error: { message: step.fail.split(' ').slice(1).join(' ') } })
    const toolCalls = step.call?.split(' && ').map((call) => {
      const [, name, args] = /^(?:call )?(\S+)\s*(.*)$/.exec(call)
      return { id: `call_${++calls}`, type: 'function', function: { name, arguments: args || '{}' } }
    })
    const content = step.say?.replaceAll('\\n', '\n') ?? ''
    const usage = { prompt_tokens: Math.ceil((body.length - shown.join('').length) / 4) + 1000 * shown.length, completion_tokens: words(content).length + 20, prompt_tokens_details: { cached_tokens: requests.length > 1 ? 1000 : 0 } }
    const finish = toolCalls ? 'tool_calls' : 'stop'
    if (!asked.stream) return json(200, { choices: [{ index: 0, finish_reason: finish, message: { role: 'assistant', content, tool_calls: toolCalls } }], usage })
    response.writeHead(200, { 'content-type': 'text/event-stream' })
    const send = (delta, finish_reason = null) => response.write(`data: ${JSON.stringify({ object: 'chat.completion.chunk', choices: [{ index: 0, delta, finish_reason }] })}\n\n`)
    const pace = step.slow ?? 8
    for (const word of words(step.think ?? '')) (send({ reasoning_content: word }), await sleep(pace))
    for (const word of words(content)) {
      if (response.destroyed) return
      send({ content: word })
      await sleep(pace)
    }
    for (const [index, call] of (toolCalls ?? []).entries()) {
      const { name, arguments: all } = call.function
      const [first, ...more] = step.slow ? words(all) : [all]
      send({ tool_calls: [{ index, ...call, function: { name, arguments: first } }] })
      for (const word of more) {
        if (response.destroyed) return
        await sleep(pace)
        send({ tool_calls: [{ index, function: { arguments: word } }] })
      }
    }
    send({}, finish)
    response.write(`data: ${JSON.stringify({ choices: [], usage })}\n\n`)
    response.end('data: [DONE]\n\n')
  })
  return new Promise((done) => server.listen(port, '127.0.0.1', () => {
    const address = `http://127.0.0.1:${server.address().port}/v1`
    done({ address, requests, close: () => (server.closeAllConnections(), server.close()) })
  }))
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) console.log((await fakeModel(Number(process.argv[2]) || 18999, { pictures: process.argv[3] })).address)
