// Screens of the app in every state, for looking at them without a model and without the real engine.
// `serve(folder, scene)` is a small web server with the built screens and an engine that only knows this one scene. The
// shapes of its answers follow src-tauri/wire. test/same-look.test.js opens each scene in two browser engines.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join } from 'node:path'

/** What the clock shows in every scene, so that "3 minutes ago" is always the same. */
export const NOW = Date.UTC(2027, 0, 5, 3)
const min = (n) => NOW - n * 60_000
const SERVER = 'http://127.0.0.1:8000/v1'
const MODEL = 'qwen3-coder-30b'
const SHOP = 'C:/work/shop'

const card = (id, title, state, more = {}) => ({ id, title, folder: SHOP, kind: 'main', state, server: SERVER, model: MODEL, with: ['browser', 'panes', 'canvas'], changed: min(1), ...more })
const others = [
  card('o1', '장바구니 수량 오류', 'idle', { changed: min(95) }),
  card('o2', '배송비 계산 바꾸기', 'idle', { changed: min(1500) }),
  card('o3', '설치 안내 쓰기', 'idle', { folder: 'C:/work/docs', changed: min(2900) }),
]

const ASK = '로그인이 금방 풀려. 원인 찾아서 고쳐 줘.'
const TITLE = '로그인 만료 고치기'
const THINK = '로그인이 금방 풀린다고 했으니 만료 시간을 정하는 곳부터 봐야 함.\n세션을 만드는 함수를 찾고 ttl의 단위를 확인함.\n밀리초에 초를 더하고 있으면 그게 원인임.'
const ANSWER = '원인은 만료 시간의 단위였습니다.\n\n`createSession`이 **밀리초**인 `Date.now()`에 **초** 단위인 `ttl`을 그대로 더했습니다. `ttl * 1000`으로 고쳤고 시험 12개가 모두 통과했습니다.\n\n| 파일 | 바꾼 것 |\n| --- | --- |\n| `src/session.ts` | `ttl * 1000` |\n| `test/session.test.ts` | 만료 시험 추가 |'

const said = (text = ASK) => ({ said: { text, pictures: [] } })
const replied = (text, thinking = '', calls = []) => ({ replied: { text, thinking, calls } })
const call = (id, tool, args) => ({ id, tool, title: '', arguments: JSON.stringify(args) })
const answered = (id, text, ok = true) => ({ answered: { call: id, ok, text } })

const READ = call(1, 'read', { path: 'src/session.ts' })
const SEARCH = call(2, 'search', { pattern: 'ttl' })
const EDIT = call(3, 'edit', { path: 'src/session.ts', old: 'expires: Date.now() + ttl', new: 'expires: Date.now() + ttl * 1000' })
const RUN = call(4, 'run', { command: 'npm test' })
const TODO = call(5, 'todo', { tasks: [] })

const looked = [said(), replied('', THINK, [READ, SEARCH]), answered(1, 'export function createSession(user, ttl) {\n  return { user, expires: Date.now() + ttl }\n}'), answered(2, 'src/session.ts:2: expires: Date.now() + ttl')]
const whole = [...looked, replied('', '더하는 값의 단위가 다름. 고치고 시험을 돌림.', [EDIT]), answered(3, 'Changed src/session.ts at line 2.'), replied('', '', [RUN]), answered(4, 'Tests  12 passed (12)'), replied(ANSWER)]

const meter = { used: 12400, window: 65536, clears_at: 40000, sums_at: 55000 }
const view = (of, items, more = {}) => ({ card: of, mode: 'ask', items: items.map((what, line) => ({ line, at: min(1), what })), lines: items.length, draft: { text: '', thinking: '', tools: [] }, queue: [], asks: [], meter, todo: [], trouble: '', ...more })

/** A scene with one chat open. `state` is the state of its card. */
function chat(name, state, items, more = {}) {
  const { view: extra, cards = [], card: cardMore, ...rest } = more
  const mine = card('me', TITLE, state, cardMore)
  return { name, open: click(TITLE, "document.querySelector('[role=tree]')"), cards: [mine, ...cards, ...others], views: { me: view(mine, items, extra) }, ...rest }
}
/** A scene with a new chat. Without a server, the app shows by itself how to connect one. */
const fresh = (name, more = {}) => ({ name, ...more, act: more.settings?.servers?.length === 0 ? more.act : [click('새 채팅'), ...(more.act ?? [])] })

/** Clicks the first button (or option) whose name or text has these words. */
const click = (words, root = 'document') => `(()=>{const el=[...${root}.querySelectorAll('button,[role=option],[role=menuitem],[role=treeitem],summary,label')].find(e=>((e.getAttribute('aria-label')||'')+' '+e.textContent).includes(${JSON.stringify(words)}));if(!el)throw Error('no '+${JSON.stringify(words)});el.click();return true})()`
const type = (text) => `(()=>{const el=document.querySelector('.pane textarea, textarea');el.focus();el.value=${JSON.stringify(text)};el.dispatchEvent(new Event('input',{bubbles:true}));return true})()`
const openSteps = `(()=>{const all=document.querySelectorAll('[role=log] button[aria-expanded=false]');if(!all.length)throw Error('no steps');all.forEach(b=>b.click())})()`

const APPROVAL = { id: 'q1', chat: 'me', tool: 'run', title: '명령 실행: npm test', detail: 'npm test', why: '', folder: SHOP, always: [] }

/** Two that do not fit in a line. Where they break is a matter of the engine, unless we say it. */
const LONG = 'C:/work/a-shop-with-a-long-name/packages/session-and-login/src/create-session-for-user.ts'
const COMMAND = 'vllm serve a-model-with-a-long-name --enable-auto-tool-choice --tool-call-parser qwen3-coder --max-model-len 65536 --gpu-memory-utilization 0.9'

export const SCENES = [
  { name: 'the start' },
  fresh('no server found', { settings: { servers: [] } }),
  fresh('a server found', { settings: { servers: [] }, find: [{ address: SERVER, models: [MODEL], kind: 'vllm' }] }),
  fresh('choosing a model', { settings: { servers: [] }, act: [`(()=>{const el=document.querySelector('input[placeholder^=http]');el.value=${JSON.stringify(SERVER)};el.dispatchEvent(new Event('input',{bubbles:true}));return true})()`, click('연결')] }),
  fresh('a new chat without a folder', { cards: [] }),
  fresh('a new chat'),
  fresh('writing the first message', { act: [type(ASK)] }),
  fresh('choosing a command', { act: [type('/')] }),
  fresh('choosing what it may do', { act: [click('물어보기')] }),
  fresh('choosing another model', { act: [click(MODEL)] }),
  fresh('choosing how much it thinks', { act: [click('생각 수준')] }),
  fresh('choosing the program', { act: [click('Novifex')] }),
  fresh('the settings of a project', { act: [click('shop 메뉴'), click('프로젝트 설정')] }),
  fresh('the server is off', { problem: true }),
  fresh('a server elsewhere', { settings: { servers: [{ address: 'https://openrouter.ai/api/v1', model: 'qwen/qwen3-coder' }] }, act: [click('Novifex')] }),
  fresh('another chat works in the folder', { cards: [card('busy', '검색 붙이기', 'running'), ...others], act: [type(ASK), click('시작')] }),

  chat('waiting in line', 'in_line', [said()], { cards: [card('busy', '검색 붙이기', 'running', { folder: 'C:/work/site' })] }),
  chat('reading', 'reading', [said()]),
  chat('thinking', 'writing', [said()], { view: { draft: { text: '', thinking: `먼저 저장소 구조를 훑어봄.\n로그인과 세션을 다루는 파일이 어디 있는지 찾음.\n` + THINK, tools: [] } } }),
  chat('thoughts unfolded', 'writing', [said()], { view: { draft: { text: '', thinking: `먼저 저장소 구조를 훑어봄.\n로그인과 세션을 다루는 파일이 어디 있는지 찾음.\n` + THINK, tools: [] } }, act: [click('생각')] }),
  chat('writing the answer', 'writing', [said()], { view: { draft: { text: '원인은 만료 시간의 단위였습니다.\n\n`createSession`이 **밀리초**인 `Date.now()`에', thinking: THINK, tools: [] } } }),
  chat('preparing a tool', 'writing', [...looked], { view: { draft: { text: '', thinking: '', tools: [{ tool: 'write', path: 'test/session.test.ts', lines: 24 }] } } }),
  chat('running a command', 'running', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { output: [{ call: 4, text: '> vitest run\n\n ✓ test/cart.test.ts (8)\n ✓ test/pay.test.ts (3)\n ⠋ test/session.test.ts' }] }),
  chat('asking for permission', 'asking', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { view: { asks: [APPROVAL] } }),
  chat('not allowed', 'idle', [said(), replied('', '', [RUN]), answered(4, '[The user did not allow this. Find another way or ask them.]', false), replied('알겠습니다. 시험은 돌리지 않았습니다.')], { act: [openSteps] }),
  { ...chat('a suggestion', 'idle', [said(), replied('세션 만료 시간을 밀리초로 고쳤습니다.')]), suggestion: '테스트도 추가하고 돌려 줘', settings: { projects: { 'c:/work/shop/': { folder: SHOP, suggest: true } } } },
  chat('a tool failed', 'idle', [said(), replied('', THINK, [READ, call(6, 'read', { path: 'src/auth.ts' })]), answered(1, 'export function createSession…'), answered(6, 'There is no file src/auth.ts.', false), replied('`src/auth.ts`는 없어서 `src/session.ts`를 봤습니다.')], { act: [openSteps] }),
  chat('steps folded', 'idle', whole),
  chat('steps unfolded', 'idle', whole, { act: [openSteps] }),
  chat('a change unfolded', 'idle', [said('만료 시간을 밀리초로 고쳐 줘'), replied('', '', [EDIT]), answered(3, 'Changed src/session.ts at line 2.'), replied('고쳤습니다.')], { act: [openSteps] }),
  chat('things to do', 'writing', [...looked], { view: { todo: [{ text: '원인 찾기', state: 'done' }, { text: '단위 고치기', state: 'open' }, { text: '시험 추가', state: 'open' }, { text: '문서 고치기', state: 'dropped' }], draft: { text: '', thinking: '단위를 고침.', tools: [] } }, act: [`(()=>{document.querySelector('.activity').click();return true})()`] }),
  chat('stopped', 'stopped', [said(), replied('', THINK, [READ]), answered(1, 'export function createSession…'), { cut: { text: '원인은 만료 시간의 단위였습니다. `createSession`이', why: 'person' } }]),
  chat('Esc pressed once', 'running', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { act: [`(()=>{document.querySelector('.chat textarea').dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));return true})()`] }),
  chat('cut off by the limit', 'idle', [said(), { cut: { text: '원인은 만료 시간의 단위였습니다. `createSession`이 밀리초인 `Date.now()`에', why: 'length' } }]),
  chat('no answer yet', 'reading', [said()], { view: { trouble: 'No answer yet after 3 min. The model server may still be reading.' } }),
  chat('trying again', 'retrying', [said()], { view: { trouble: 'No answer from the model server: connection refused' } }),
  chat('failed', 'failed', [said(), { failed: { reason: 'The model server answered 500: internal error' } }]),
  chat('messages waiting', 'running', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { view: { queue: [{ place: 1, when: 'now', text: '시험은 하나만 돌려', pictures: null }, { place: 2, when: 'after', text: '끝나면 커밋 메시지도 적어 줘', pictures: null }] } }),
  chat('writing while it works', 'running', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { act: [type('시험은 하나만 돌려')] }),
  chat('how much it thinks', 'idle', whole, { card: { effort: 'high' }, view: { meter: { ...meter, effort: 'high', speed: 2800 } }, act: [click('생각 수준')] }),
  chat('another level reads the chat again', 'idle', whole, { card: { effort: 'low' }, view: { meter: { ...meter, used: 94000, window: 262144, effort: 'high', speed: 2700 } }, act: [click('생각 수준')] }),
  chat('back to a level that may read the chat again', 'idle', whole, { card: { effort: 'low' }, view: { meter: { ...meter, used: 94000, window: 262144, effort: 'high', earlier: ['high', 'low'], speed: 2700 } }, act: [click('생각 수준')] }),
  chat('what fills the context', 'idle', whole, { view: { meter: { used: 47000, window: 65536, clears_at: 40000, sums_at: 55000 } }, act: [click('컨텍스트')] }),
  chat('summed up', 'idle', [said(), replied('앞부분을 봤습니다.'), 'cleared', { summed: { text: '## 요약\n\n- 로그인 만료 원인을 찾는 중' } }, 'continued', replied('이어서 하겠습니다.')]),
  chat('a helper at work', 'running', [said(), replied('살펴볼 곳이 많아 도우미를 보냈습니다.')], { view: { todo: [{ text: '원인 찾기', state: 'done' }, { text: '단위 고치기', state: 'open' }] }, cards: [card('h1', '테스트 구조 살펴보기', 'running', { kind: 'agent', parent: 'me', chosen: 'explore' })], child: { h1: [said('테스트 구조를 살펴봐 줘')] }, act: [`(()=>{document.querySelector('.activity').click();return true})()`] }),
  chat('a side chat', 'running', [said(), replied('시험을 돌려 보겠습니다.', '', [RUN])], { cards: [card('s1', 'ttl이 뭐야?', 'idle', { kind: 'side', parent: 'me' })], child: { s1: [said('ttl이 뭐야?'), replied('time to live, 곧 유지 시간입니다.')] }, act: [click('곁에서 묻기')] }),
  chat('allowing everything', 'idle', whole, { act: [click('물어보기'), click('모두 허용')] }),
  chat('used elsewhere', 'elsewhere', whole),
  chat('the folder is gone', 'idle', whole, { card: { gone: true, copy_of: SHOP, folder: 'C:/work/shop-copy' } }),
  chat('the server was removed', 'idle', whole, { settings: { removed: [SERVER], servers: [{ address: 'http://127.0.0.1:8001/v1', model: 'gemma-3-27b' }] } }),

  { name: 'every state in the list', cards: [card('a', '확인 필요한 채팅', 'asking'), card('b', '실패한 채팅', 'failed'), card('c', '실행 중인 채팅', 'running'), card('d', '읽는 중인 채팅', 'reading'), card('e', '쓰는 중인 채팅', 'writing'), card('f', '다시 시도 중', 'retrying'), card('g', '차례를 기다림', 'in_line'), card('h', '멈춘 채팅', 'stopped', { changed: min(12) }), card('i', '다른 곳에서 사용', 'elsewhere', { changed: min(20) }), card('j', '방금 끝남(안 봄)', 'running'), card('k', '본 채팅', 'idle', { changed: min(200) })], ends: 'j' },
  chat('long words', 'asking', [said(`${LONG}을 봐 줘`), replied(`${LONG}와 \`${LONG}\`를 봤고 https://example.com/a-long-address/with-many-parts/that-goes-on-and-on/until-the-line-ends?and=more&and-more=still 도 봤습니다.\n\n\`${COMMAND}\`로 켭니다.\n\n\`\`\`sh\n${COMMAND}\n\`\`\``), replied('', '', [call(21, 'run', { command: COMMAND })])], { view: { asks: [{ ...APPROVAL, title: `명령 실행: ${COMMAND}`, detail: COMMAND, folder: LONG }] }, card: { folder: LONG } }),
  chat('every state of a step', 'idle', [said('상태를 모두 보여 줘'), replied('', THINK, [READ, call(11, 'run', { command: 'npm run deploy' }), call(12, 'run', { command: 'git push' }), call(13, 'run', { command: 'npm run dev' }), call(14, 'write', { path: 'docs/a.md', content: 'x' }), call(15, 'run', { command: 'npm run build' }), call(16, 'run', { command: 'npm run watch' })]), answered(1, 'ok'), answered(11, 'Exit code 1', false), answered(12, '[The user did not allow this. Find another way or ask them.]', false), answered(13, '[The user stopped the work. This may be half done.]', false), answered(14, '[Not run: the user stopped the work.]', false), answered(15, '[The app closed while this was running. Nobody knows whether it finished. Look at how things are before you try again.]', false), answered(16, '[It runs in the background and is stopped when this answer ends.]')], { act: [openSteps.replace('all.forEach(b=>b.click())', 'all[0].click()')] }),

  { name: 'the shortcuts', act: [click('단축키')], focus: true },
  { name: 'going somewhere', keys: 'Control+k', focus: true },
  { name: 'settings: servers', at: { pane: 'settings', page: 'servers' } },
  { name: 'settings: changing a server', at: { pane: 'settings', page: 'servers' }, act: [click('고치기'), click('특별한 경우에만')], focus: true },
  { name: 'settings: permissions', at: { pane: 'settings', page: 'permissions' } },
  { name: 'settings: notes', at: { pane: 'settings', page: 'memory' } },
  { name: 'settings: looks', at: { pane: 'settings', page: 'looks' } },
  { name: 'skills', at: { pane: 'extend', folder: SHOP } },
  { name: 'adding an MCP server', at: { pane: 'extend', folder: SHOP }, act: [click('MCP 서버'), click('서버 추가')], focus: true },
  { name: 'adding an MCP server by hand', at: { pane: 'extend', folder: SHOP }, act: [click('MCP 서버'), click('서버 추가'), click('직접 채우기')] },
  { name: 'tests of models', at: { pane: 'evaluate' } },
  { name: 'starting a test', at: { pane: 'evaluate' }, act: [click('첫 시험 시작')], focus: true },
  { name: 'a file', at: { pane: 'files', folder: SHOP, path: 'src/session.ts' } },
]

const FILE = `export function createSession(user, ttl) {\n  // 만료 시간은 밀리초\n  return { user, expires: Date.now() + ttl * 1000 }\n}\n`
const TASKS = [['repair', 'Repair a file', 3], ['rename', 'Rename in a project', 6]].map(([id, title, minutes]) => ({ id, title, about: 'A small job.', minutes }))
const SKILLS = [
  { name: 'code-review', about: '바뀐 코드를 검토함', from: 'project', path: 'C:/work/shop/.agents/skills/code-review/SKILL.md', on: true, size: 420, cost: 60 },
  { name: 'commit', about: '커밋 메시지를 씀', from: 'person', path: 'C:/me/skills/commit/SKILL.md', on: true, offered: true, size: 180, cost: 40 },
]

/** The answer to an order as [area, name, value], or nothing if this engine does not know it. */
function answer(scene, kept, area, name, value) {
  const settings = () => ({ settings: { values: kept, from: {}, problems: [], used_in: {}, file: 'settings.json' } })
  const finding = { id: 'reach.silent', title: 'Model server', text: 'The server does not answer.', fix: 'Start it, or check the address.', values: {} }
  const report = scene.problem ? { kind: 'unknown', models: [], findings: [finding] } : { kind: 'vllm', models: [MODEL, 'qwen3-8b'], window: 65536, at_once: 4, findings: [] }
  const parts = [['guide', 3100], ['tools', 6200], ['said', 900], ['files', 24000], ['commands', 7000], ['replies', 3800], ['thinking', 2000]]
  // `film` of a scene is { bytes, kind }: every file is this film or sound then.
  const size = scene.film?.bytes.length ?? FILE.length
  const known = {
    chat: {
      list: () => ({ list: scene.cards ?? others }),
      drafts: () => ({ drafts: [] }),
      guests: () => ({ guests: [{ id: 'codex', title: 'Codex CLI', version: '0.170.0' }, { id: 'claude', title: 'Claude Code', version: '2.1.318' }] }),
      open: ({ chat }) => ({ open: scene.views?.[chat] ?? view(scene.cards.find(({ id }) => id === chat), scene.child?.[chat] ?? [said('해 줘')]) }),
      context: () => ({ context: { used: 47000, window: 65536, reserve: 8192, clears_at: 40000, sums_at: 55000, counted: true, rules_cut: null, parts: parts.map(([kind, tokens]) => ({ kind, tokens, pieces: [] })) } }),
    },
    settings: { read: settings, write: ({ values }) => (Object.assign(kept, values), settings()), memories: () => ({ memories: [{ name: '시험', text: '시험은 npm test로 돌림', changed: min(60) }] }) },
    extend: { list: () => ({ list: { skills: SKILLS, plugins: [], mcp: [], problems: [], cost: 40, place: 'C:/me/skills' } }) },
    model: { find: () => ({ found: scene.find ?? [] }), check: () => ({ report }) },
    files: {
      known: ({ paths }) => ({ known: paths.map((path) => ({ path, folder: false, size, changed: min(5) })) }),
      list: ({ paths }) => ({ listed: paths.map((path) => ({ path, more: false, why: '', entries: path === 'src' ? [{ name: 'session.ts', folder: false, size: 160, changed: min(5), ignored: false }] : [{ name: 'src', folder: true, size: 0, changed: min(5), ignored: false }, { name: 'README.md', folder: false, size: 80, changed: min(9), ignored: false }] })) }),
      marks: () => ({ marks: { 'src/session.ts': 'changed' } }),
      read: ({ path }) => ({ content: { path, size: scene.film?.size ?? size, changed: min(5), what: scene.film ? { media: { kind: scene.film.kind } } : { text: { text: FILE, cut: false } } } }),
      piece: ({ from }) => ({ piece: { base64: scene.film.bytes.subarray(from, from + (1 << 16)).toString('base64'), size, changed: min(5) } }),
    },
    evaluate: { tasks: () => ({ tasks: TASKS }), records: () => ({ records: [] }), now: () => ({ now: null }), used: () => ({ used: { models: [], guests: [] } }) },
    work: { can_copy: () => ({ left: [] }) },
  }[area]?.[name]?.(value)
  return known ? { [area]: known } : { ok: null }
}

const TYPES = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.wasm': 'application/wasm' }

/** Resolves with { url, close }. */
export async function serve(folder, scene) {
  const kept = { screen: { language: 'ko' }, servers: [{ address: SERVER, model: MODEL }], mode: 'ask', trust: { run: false, outside: false, reach: false }, removed: [], roles: {}, projects: {}, ...scene.settings }
  const watchers = new Map()
  const send = (event) => watchers.forEach((n, watcher) => (watchers.set(watcher, n + 1), watcher.write(`data: ${JSON.stringify({ n: n + 1, event })}\n\n`)))
  const server = createServer(async (request, response) => {
    const path = new URL(request.url, 'http://x').pathname
    if (path === '/engine/notes') {
      response.writeHead(200, { 'content-type': 'text/event-stream' }).write(': hello\n\n')
      return void watchers.set(response, 0)
    }
    if (path === '/engine/orders') {
      let body = ''
      for await (const part of request) body += part
      response.writeHead(204).end()
      const { id, do: order } = JSON.parse(body)
      const [area] = Object.keys(order)
      const [name, value] = typeof order[area] === 'string' ? [order[area]] : Object.entries(order[area] ?? {})[0] ?? []
      send({ done: { id, answer: answer(scene, kept, area, name, value) } })
      if (name === 'open') for (const output of scene.output ?? []) send({ chat: { output: { chat: 'me', ...output } } })
      if (name === 'open' && scene.suggestion) send({ chat: { suggestion: { chat: 'me', text: scene.suggestion } } })
      if (name === 'list' && scene.ends) setTimeout(() => send({ chat: { card: { ...scene.cards.find(({ id }) => id === scene.ends), state: 'idle' } } }), 300)
      return
    }
    const file = path === '/' ? '/index.html' : path
    const bytes = await readFile(join(folder, file)).catch(() => null)
    response.writeHead(bytes ? 200 : 404, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(bytes)
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const at = scene.at ? `?at=${encodeURIComponent(JSON.stringify(scene.at))}` : ''
  return { url: `http://127.0.0.1:${server.address().port}/${at}`, close: () => (server.closeAllConnections(), server.close()) }
}
