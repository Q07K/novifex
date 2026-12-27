<script setup>
// Help for people whose server is not running yet. The programs are in the order of the alphabet.
import { ChevronRight } from '../ui/icons.js'
import { words } from '../words.js'
import Marked from './Marked.vue'

const t = words({
  en: {
    title: 'I have no server yet, or it is not running',
    intro: 'Novifex has no model of its own. One of these free programs runs a model on your computer. Any other server with an OpenAI-compatible API works as well.',
    model: 'The model has to be able to call tools, and it needs room to read: 32,768 tokens or more.',
    llama: 'For the terminal. With a model file in the GGUF format: `llama-server -m model.gguf -c 32768`',
    studio: 'A program with windows. Download and load a model, then start the server under "Developer".',
    ollama: 'Runs in the background. Fetch a model with `ollama pull` and its name. It often starts with little room, so raise the context length in its settings, or set `OLLAMA_CONTEXT_LENGTH=32768`.',
    vllm: 'For Linux and strong graphics cards: `vllm serve` and the name of the model, with `--enable-auto-tool-choice --tool-call-parser` and the fitting parser. The check of the server names it for many models.',
  },
  ko: {
    title: '서버가 아직 없거나 켜져 있지 않을 때',
    intro: '이 앱에는 모델이 들어 있지 않습니다. 아래 무료 프로그램 가운데 하나로 내 컴퓨터에서 모델을 켤 수 있습니다. OpenAI 호환 API가 있는 다른 서버도 됩니다.',
    model: '도구를 부를 줄 아는 모델이어야 하고, 컨텍스트가 32,768토큰 이상이어야 합니다. 컨텍스트는 모델이 한 번에 읽고 쓸 수 있는 양입니다.',
    llama: '터미널에서 씁니다. GGUF 모델 파일이 있으면 `llama-server -m model.gguf -c 32768`',
    studio: '창이 있는 프로그램입니다. 모델을 내려받아 불러온 뒤 "Developer"에서 서버를 켭니다.',
    ollama: '뒤에서 조용히 돕니다. `ollama pull` 뒤에 모델 이름을 적어 내려받습니다. 처음에는 컨텍스트가 작을 때가 많으니, 설정에서 늘리거나 `OLLAMA_CONTEXT_LENGTH=32768`을 정해 주세요.',
    vllm: '리눅스와 좋은 그래픽 카드에 맞습니다. `vllm serve` 뒤에 모델 이름을 적고 `--enable-auto-tool-choice --tool-call-parser`와 알맞은 파서를 붙입니다. 많은 모델은 서버를 확인할 때 앱이 파서 이름을 알려 줍니다.',
  },
})
</script>

<template>
  <details>
    <summary><ChevronRight :size="16" aria-hidden="true" />{{ t('title') }}</summary>
    <div class="inside">
      <p>{{ t('intro') }}</p>
      <dl>
        <div v-for="[name, key] in [['llama.cpp', 'llama'], ['LM Studio', 'studio'], ['Ollama', 'ollama'], ['vLLM', 'vllm']]" :key="key">
          <dt>{{ name }}</dt>
          <dd class="muted"><Marked :text="t(key)" /></dd>
        </div>
      </dl>
      <p>{{ t('model') }}</p>
    </div>
  </details>
</template>

<style scoped>
summary {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-small);
  font-weight: var(--weight-medium);
}

.inside,
dl {
  display: grid;
  gap: var(--space-12);
  margin: 0;
}

.inside {
  padding-top: var(--space-8);
}

dt {
  font-weight: var(--weight-semibold);
}

dd {
  margin: 0;
  line-height: 24px;
}
</style>
