<script setup>
import { NotebookPen, CircleCheck, HardDrive, Info, OctagonX, Server, Shield, SunMoon } from '../ui/icons.js'
import { computed, onMounted, ref, watch } from 'vue'
import { fromEngine } from '../engine-words.js'
import { open } from '../layout/layout.js'
import { attempt, readSettings, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Pane from '../ui/Pane.vue'
import { words } from '../words.js'
import About from './About.vue'
import Looks from './Looks.vue'
import Memory from './Memory.vue'
import Permissions from './Permissions.vue'
import { failures, last } from './save.js'
import Servers from './Servers.vue'

const props = defineProps({ at: { type: Object, required: true } })
const t = words({
  en: { settings: 'Settings', servers: 'Model servers', permissions: 'Permissions', memory: 'Memory', looks: 'Appearance', about: 'About', at_once: 'Changes are saved at once', saved: 'Saved', failed: 'Not saved' },
  ko: { settings: '설정', servers: '모델 서버', permissions: '권한', memory: '메모', looks: '화면', about: '정보', at_once: '바꾸면 바로 저장', saved: '저장됨', failed: '저장하지 못함' },
})
const pages = {
  servers: { icon: Server, view: Servers },
  permissions: { icon: Shield, view: Permissions },
  memory: { icon: NotebookPen, view: Memory },
  looks: { icon: SunMoon, view: Looks },
  about: { icon: Info, view: About },
}
const page = computed(() => (pages[props.at.page] ? props.at.page : 'servers'))

// The file can also be changed by hand.
onMounted(() => attempt(readSettings))

/** What became of the last change: "saved", which goes away soon, or "failed", which stays until the next change or another page. */
const told = ref('')
let timer
watch(last, ({ saved }) => {
  clearTimeout(timer)
  told.value = saved ? 'saved' : 'failed'
  if (saved) timer = setTimeout(() => (told.value = ''), 2500)
})
watch(page, () => told.value === 'failed' && (told.value = ''))
</script>

<template>
  <Pane :title="t('settings')" fixed>
    <template #title>
      <HardDrive :size="16" aria-hidden="true" />
      <span class="main clip" :title="t('at_once')">{{ t('at_once') }}</span>
      <span class="more clip" :title="state.settings.file">{{ state.settings.file }}</span>
    </template>
    <template #buttons>
      <span class="told" :class="told" role="status"><template v-if="told"><component :is="told === 'saved' ? CircleCheck : OctagonX" :size="16" aria-hidden="true" />{{ t(told) }}</template></span>
    </template>
    <div class="settings">
      <div class="split">
        <nav :aria-label="t('settings')">
          <button v-for="({ icon }, name) in pages" :key="name" type="button" class="row" :aria-current="name === page" @click="open({ pane: 'settings', page: name })">
            <component :is="icon" :size="16" aria-hidden="true" />{{ t(name) }}
          </button>
        </nav>
        <div class="paper">
          <div class="page">
            <div class="inside">
              <Banner v-for="problem in state.settings.problems" :key="problem" tone="warning" :text="fromEngine(problem)" />
              <!-- That page has two faces, each with a title of its own. -->
              <h1 v-if="page !== 'servers'">{{ t(page) }}</h1>
              <component :is="pages[page].view" :key="page + failures" />
            </div>
          </div>
        </div>
      </div>
    </div>
  </Pane>
</template>

<style scoped>
.main {
  min-width: 0;
}

.told {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  white-space: nowrap;
}

.saved {
  color: var(--color-success);
}

.failed {
  color: var(--color-danger);
}

/* With "size", a long page scrolls in here and never makes the window's grid taller. */
.settings {
  height: 100%;
  container-type: size;
}

.split {
  display: grid;
  grid-template-columns: 200px minmax(0, 1fr);
  height: 100%;
}

nav {
  display: grid;
  align-content: start;
  gap: var(--space-4);
  padding: var(--space-8);
  overflow: auto;
}

nav .row {
  white-space: nowrap;
}

nav .row[aria-current='false']:hover {
  background: var(--color-hover);
}

.paper {
  margin: 0 var(--space-16) var(--space-16) 0;
}

.page {
  height: 100%;
  overflow: auto;
}

.inside {
  display: grid;
  gap: var(--space-24);
  max-width: 720px;
  padding: var(--space-24);
}

@container (max-width: 640px) {
  .split {
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
  }

  nav {
    display: flex;
    flex-wrap: wrap;
  }

  .paper {
    margin-inline-start: var(--space-16);
  }

  nav .row {
    flex: none;
    width: auto;
  }

  .inside {
    padding: var(--space-16);
  }
}
</style>
