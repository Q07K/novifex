<script setup>
// Where the work of a page happens: its branch and its folder, and whether that is a copy of the project. Without a branch, only the
// folder. With little room the path goes first, then the branch is cut. That it is a copy stays.
import { Folder, GitBranch } from '../ui/icons.js'
import { computed } from 'vue'
import { words } from '../words.js'
import { useBranch } from './branch.js'
import InCopy from './InCopy.vue'
import { isCopy } from './projects.js'

const props = defineProps({ folder: { type: String, required: true } })
const t = words({ en: { branch: 'Branch', copy: 'Copy' }, ko: { branch: '브랜치', copy: '워크트리' } })
const branch = useBranch(() => props.folder)
/** All of it, for when a part is cut. */
const whole = computed(() => [branch(), isCopy(props.folder) && t('copy'), props.folder].filter(Boolean).join('\n'))
</script>

<template>
  <span class="place" :class="{ bare: !branch(), early: branch() === undefined }" :title="whole">
    <span class="first">
      <component :is="branch() ? GitBranch : Folder" :size="16" aria-hidden="true" />
      <span v-if="branch()" class="main clip"><span class="unseen">{{ t('branch') }} </span>{{ branch() }}</span>
      <InCopy :folder="folder" />
    </span>
    <span class="more clip">{{ folder }}</span>
  </span>
</template>

<style scoped>
/* One line high. Without room for a piece of the path that says anything, it wraps to the next line, where nobody sees it. */
.place {
  display: flex;
  flex-wrap: wrap;
  gap: 0 var(--space-8);
  align-items: center;
  align-content: start;
  min-width: 0;
  max-height: var(--space-20);
  overflow: clip;
}

.first {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
  max-width: 100%;
}

svg {
  flex: none;
}

.main {
  font-weight: var(--weight-medium);
}

.more {
  flex: 1 0 var(--space-64);
  max-width: max-content;
  color: var(--color-text-muted);
  font: var(--text-caption);
}

/* Git answers before anyone has read the path, which would then move aside for the branch. So it only shows if git is slow. */
.early {
  animation: early 1ms 300ms backwards;
}

@keyframes early {
  from {
    visibility: hidden;
  }
}

/* The path is all there is, so it is cut instead. */
.bare {
  flex-wrap: nowrap;
}

.bare > .first {
  flex: none;
}

.bare > .more {
  flex: 0 1 auto;
}
</style>
