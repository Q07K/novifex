// Findings of a check in Korean. The engine writes them in English; src-tauri/engine/src/check.rs has the same names.
import { toKorean } from '../engine-korean.js'

const TITLES = { reach: '연결', answer: '대답', tools: '도구', result: '도구 결과', cache: '읽은 것 기억하기', speed: '빠르기', window: '컨텍스트 크기', memory: '그래픽 카드', many: '여러 채팅' }

export const TEXTS = {
  'reach.address': '이 주소는 쓸 수 없습니다.',
  'reach.unknown': '이 이름의 컴퓨터를 찾지 못했습니다: {name}',
  'reach.secure': '서버는 있지만 보안 연결(https)이 되지 않습니다.',
  'reach.nobody': '{place}에서 아무 대답이 없습니다.',
  'reach.away': '{place}에서 아무 대답이 없습니다.',
  'reach.page': '이 주소에는 모델 서버가 아니라 웹 페이지가 있습니다.',
  'reach.silent': '서버에 닿았지만 10초 동안 대답이 없습니다.',
  'reach.badkey': '서버가 이 API 키를 받아들이지 않습니다.',
  'reach.key': '이 서버를 쓰려면 API 키가 필요합니다.',
  'reach.loading': '서버가 아직 모델을 불러오고 있습니다.',
  'reach.missing': '대답은 오지만 모델 목록이 없습니다.',
  'reach.status': '서버가 오류 {code}을(를) 보냈습니다: {message}',
  'reach.other': '대답은 오지만 모델 서버의 대답이 아닙니다.',
  'reach.empty': '서버는 있지만 모델이 아직 없습니다.',
  'answer.empty': '모델이 빈 대답을 했습니다.',
  'answer.odd': '숫자를 세어 달라고 했더니 이렇게 썼습니다: "{text}"',
  'answer.whole': '대답은 하지만 다 쓴 뒤에 한꺼번에 옵니다. 쓰는 동안에는 화면에 아무것도 보이지 않습니다.',
  'answer.good': '대답을 잘하고, 쓰는 대로 바로 보내 줍니다.',
  'answer.gone': '서버에 {model} 모델이 없습니다.',
  'answer.silent': '모델이 5분 동안 아무 말도 하지 않았습니다.',
  'answer.stream': '서버가 대답을 조금씩 나누어 보내지 않습니다. 이 앱에는 그 기능이 필요합니다.',
  'answer.failed': '서버가 대답하지 못했습니다: {message}',
  'tools.text': '모델은 도구를 부르는데 서버가 그것을 보통 글로 넘깁니다. 대개는 알아볼 수 있지만 늘 되지는 않습니다.',
  'tools.second': '두 번째에야 도구를 제대로 불렀습니다. 가끔 잘못 부를 수 있습니다.',
  'tools.good': '도구를 제대로 부릅니다. 파일을 읽고 고치고 명령을 실행할 수 있습니다.',
  'tools.long': '생각이 너무 길어서 도구를 부르지 못하고 끝났습니다.',
  'tools.wrong': '도구를 부르지만 잘못 부릅니다. 파일을 읽으라고 했는데 다른 일을 했습니다.',
  'tools.none': '도구를 부르지 않고 글만 썼습니다. 이대로는 파일을 읽거나 고칠 수 없습니다.',
  'tools.jinja': 'llama.cpp가 도구 기능 없이 켜져 있습니다. 이대로는 파일을 읽거나 고칠 수 없습니다.',
  'tools.vllm': 'vLLM이 도구 기능 없이 켜져 있습니다. 이대로는 파일을 읽거나 고칠 수 없습니다.',
  'tools.unable': '이 모델은 도구를 쓰지 못합니다. 그래서 파일을 읽거나 고칠 수 없습니다.',
  'tools.space': '도구를 넣은 짧은 요청도 이 서버의 컨텍스트를 넘습니다.',
  'tools.failed': '도구를 넣은 요청을 서버가 처리하지 못합니다: {message}',
  'result.failed': '도구의 결과를 보내면 서버가 실패합니다: {message}',
  'result.good': '도구의 결과를 읽고 알맞게 씁니다.',
  'result.long': '대답하기 전에 생각을 아주 오래 합니다. 일하는 단계마다 그만큼 기다리게 됩니다.',
  'result.missed': '파일 내용을 받고도 무엇이 들어 있는지 말하지 못했습니다. 실제 일에서는 흐름을 놓치게 됩니다.',
  'cache.good': '서버가 읽은 것을 기억합니다. 단계마다 새로 늘어난 것만 읽습니다.',
  'cache.none': '서버가 똑같은 앞부분을 두 번 읽었습니다. 채팅이 길어지면 단계마다 다시 기다리게 됩니다.',
  'speed.slow': '1초에 약 {writes}토큰을 쓰고 약 {reads}토큰을 읽습니다. 파일 몇 개를 읽는 데 약 {wait}초가 걸리고, 일 하나에는 그런 단계가 많습니다.',
  'speed.slowly': '1초에 약 {writes}토큰을 씁니다. 일 하나에 단계가 많아서 오래 기다리게 됩니다.',
  'speed.good': '1초에 약 {writes}토큰을 쓰고 약 {reads}토큰을 읽습니다.',
  'speed.writes': '1초에 약 {writes}토큰을 씁니다.',
  'window.typed': '서버가 컨텍스트 크기를 알려 주지 않습니다. 앱은 직접 적은 {window}토큰으로 보고 일합니다.',
  'window.unknown': '서버가 컨텍스트 크기를 알려 주지 않습니다. 앱은 8,192토큰으로 보고 일하는데, 이는 적은 양입니다.',
  'window.tiny': '모델이 한 번에 {window}토큰만 읽고 쓸 수 있습니다. 파일 몇 개면 가득 차서 실제 일을 하기에는 너무 적습니다.',
  'window.small': '모델이 한 번에 {window}토큰을 읽고 쓸 수 있습니다. 작은 일은 되지만 긴 일에서는 앞 내용을 자주 줄여야 합니다.',
  'window.large': '모델이 한 번에 {window}토큰을 읽고 쓸 수 있습니다. 앱은 이 크기를 모두 쓸 수 있습니다. 다만 아주 긴 채팅을 다시 읽으려면 로컬 모델은 몇 분씩 걸려서, 앞 대화는 그보다 일찍 줄입니다. 언제부터 줄일지는 서버 설정에서 바꿀 수 있습니다.',
  'window.good': '모델이 한 번에 {window}토큰을 읽고 쓸 수 있습니다. 실제 일을 하기에 충분합니다.',
  'memory.split': '모델의 {part}%가 그래픽 카드 메모리에 들어가지 못했습니다. 그래서 훨씬 느립니다.',
  'many.more': '서버가 요청 {count}개를 동시에 처리할 수 있습니다. 앱은 채팅마다 빠르도록 하나씩 보냅니다. 설정에서 바꿀 수 있습니다.',
  'many.one': '서버가 요청을 하나씩 처리합니다. 여러 채팅은 차례를 기다립니다.',
}

export const FIXES = {
  address: '주소는 이런 모양입니다: `http://127.0.0.1:8000/v1`',
  name: '이름을 잘못 적지 않았는지 보세요. 컴퓨터의 번호를 적어도 됩니다. 예: `http://192.168.0.5:8000/v1`',
  secure: '집이나 회사 안의 서버는 보통 `https://`가 아니라 `http://`를 씁니다.',
  start: '서버를 켜거나, 서버 화면에 나온 포트 번호와 같은지 보세요.',
  network: '서버가 켜져 있고 다른 컴퓨터의 연결을 받는지 보세요. llama.cpp, vLLM, SGLang은 `--host 0.0.0.0`, Ollama는 `OLLAMA_HOST=0.0.0.0`, LM Studio는 "Serve on Local Network"를 켭니다.',
  page: '채팅 화면의 주소 말고 모델 서버의 주소를 넣으세요. 대개 포트가 다르고 `/v1`로 끝납니다.',
  again: '모델을 불러오는 중일 수 있습니다. 잠시 뒤 다시 해 보고, 그래도 안 되면 서버를 다시 켜세요.',
  key: '서버를 켤 때 정한 키를 넣으세요.',
  wait: '잠시 뒤 다시 해 보세요.',
  compare: '주소와 포트가 서버 화면에 나온 것과 같은지 보세요. 대개 `/v1`로 끝납니다.',
  log: '서버의 창이나 로그에 자세한 내용이 있습니다.',
  pull: '`ollama pull` 뒤에 모델 이름을 적어 내려받으세요.',
  download: 'LM Studio에서 모델을 먼저 내려받으세요.',
  with_model: '모델을 지정해서 서버를 켜세요.',
  restart: '다른 모델을 써 보거나 서버를 다시 켜세요.',
  damaged: '채팅에서도 엉뚱한 대답을 하면 모델 파일이 깨졌거나 서버와 맞지 않는 것입니다. 다른 모델이나 같은 모델의 다른 파일을 써 보세요.',
  buffering: '앱과 서버 사이에 다른 프로그램이 있다면 그 프로그램의 버퍼링을 끄세요.',
  choose: '목록에서 다른 모델을 고르세요.',
  smaller: '이 컴퓨터에 너무 큰 모델일 수 있습니다. 더 작은 모델을 쓰거나 서버를 다시 켜세요.',
  streaming: '서버 설정에서 "streaming"을 찾아 켜거나 서버를 새 버전으로 올리세요.',
  jinja: 'llama.cpp를 `--jinja`를 붙여 켜세요. `--no-jinja`와 `--skip-chat-parsing`은 빼세요.',
  jinja_or_model: '도구나 에이전트용으로 만든 모델을 써 보세요. 이미 그런 모델이면 llama.cpp를 `--no-jinja` 없이 켜거나, 도구를 아는 채팅 템플릿을 `--chat-template-file`로 넣으세요.',
  vllm_parser: 'vLLM을 `--enable-auto-tool-choice --tool-call-parser {parser}`를 붙여 켜세요. 설명서에 이런 모델은 이렇게 켜라고 나와 있습니다.',
  vllm_template: 'vLLM을 `--enable-auto-tool-choice --tool-call-parser {parser}`를 붙여 켜세요. 설명서에 이런 모델은 이렇게 켜라고 나와 있습니다. `examples` 폴더는 vLLM 소스 코드에 들어 있습니다.',
  vllm_tools: 'vLLM을 `--enable-auto-tool-choice --tool-call-parser`와 이 모델에 맞는 파서를 붙여 켜세요. 파서 목록은 vLLM 설명서의 "Tool Calling"에 있습니다. 거기에 없으면 모델을 소개하는 공식 페이지에 적혀 있을 때가 많습니다.',
  sglang_tools: 'SGLang을 `--tool-call-parser auto`를 붙여 켜세요. 그러면 모델의 채팅 템플릿을 보고 알맞은 파서를 스스로 고릅니다.',
  newer: '서버를 새 버전으로 올리거나 다른 모델을 써 보세요.',
  larger: '더 큰 모델이나 덜 줄인(양자화) 파일이 낫습니다.',
  think_less: '모델의 생각을 줄이거나 끄세요. 많은 모델은 서버 설정의 추가 항목에 `{"chat_template_kwargs": {"enable_thinking": false}}`를 넣으면 됩니다.',
  tool_model: '도구나 에이전트용으로 만든 모델을 써 보세요.',
  template: '모델의 채팅 템플릿이 맞지 않습니다. 서버를 새 버전으로 올리거나 같은 모델의 다른 파일을 쓰세요.',
  other_model: '다른 모델을 써 보세요. 다른 모델은 된다면 이 모델의 채팅 템플릿이 서버와 맞지 않는 것입니다.',
  swa: '`--swa-full`을 붙여야 하는 모델이 있습니다. 대신 메모리를 더 씁니다.',
  prefix: 'vLLM을 `--enable-prefix-caching`을 붙여 켜세요.',
  graphics: '더 작은 모델이 빠릅니다. 그래픽 카드 메모리에 모두 들어가는 모델이면 가장 좋습니다.',
  llama_one: 'llama.cpp를 `-c 32768 -np 1`을 붙여 켜세요. `-np 1`이 없으면 여러 채팅이 이 양을 나누어 쓸 수 있습니다.',
  llama_window: 'llama.cpp를 `-c 32768`을 붙여 켜세요.',
  vllm_window: 'vLLM을 `--max-model-len 32768`을 붙여 켜세요.',
  sglang_window: 'SGLang을 `--context-length 32768`을 붙여 켜세요.',
  ollama_window: 'Ollama 앱의 설정에서 컨텍스트 크기를 늘리거나, `OLLAMA_CONTEXT_LENGTH=32768`을 정하고 Ollama를 켜세요. Ollama는 에이전트에 `64000`을 권합니다. 그래픽 카드 메모리가 넉넉할 때 그렇게 하세요.',
  studio_window: 'LM Studio의 My Models에서 이 모델의 톱니바퀴를 눌러 컨텍스트 크기를 32768로 바꾸고, 모델을 다시 불러오세요.',
  any_window: '서버를 켤 때 컨텍스트 크기를 32768토큰으로 정하세요.',
  enter_window: '이 서버의 "컨텍스트 크기" 칸에 크기를 적으세요.',
  less: '더 작은 모델을 쓰거나 컨텍스트 크기를 줄이세요.',
}

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '')

/** A finding in the language of the person. One that this version does not know stays in English. */
export function say(finding, language) {
  const { id, title, text, fix, values = {} } = finding
  if (language !== 'ko' || !TEXTS[id]) return { title, text, fix }
  // An error of the server is told in a sentence of the engine.
  return { title: TITLES[id.split('.')[0]], text: fill(TEXTS[id], { ...values, message: toKorean(values.message) }), fix: FIXES[values.fix] ? fill(FIXES[values.fix], values) : fix }
}

/** "Start it with `--jinja`." → [{ text }, { code }, { text }] */
export const parts = (text) => text.split('`').map((part, n) => (n % 2 ? { code: part } : { text: part })).filter((part) => part.code ?? part.text)

const ORDER = ['good', 'warning', 'bad']
/** Which model of a server is marked as failed once `model` is saved. A check says nothing about other models. */
export function failedOf(check, model, before) {
  if (check?.model !== model || check.stopped) return before
  return check.error || worst(check.findings) === 'bad' ? model : undefined
}

/** The worst level of these findings. */
export const worst = (findings) => ORDER[Math.max(0, ...findings.map((f) => ORDER.indexOf(f.level)))]
