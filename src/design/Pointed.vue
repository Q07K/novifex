<script setup>
// Small changes that the person makes by hand to what they point at.
import { computed, reactive, ref, watch } from 'vue'
import Field from '../ui/Field.vue'
import { toHex } from './describe.js'
import { FIELDS, withUnit } from './edits.js'
import { wordsOf } from './source.js'
import { t } from './texts.js'

const props = defineProps({
  /** As heard.js gives them. */
  picked: { type: Array, required: true },
  source: { type: String, required: true },
  /** The open changes of all elements, as in edits.js. */
  changes: { type: Array, required: true },
  /** The number a saved change gets, or 0 if the source cannot be changed here. */
  next: { type: Number, default: 0 },
})
const emit = defineEmits(['change'])

const one = computed(() => (props.picked.length === 1 ? props.picked[0] : null))
const canChange = computed(() => props.next > 0 && one.value?.mark >= 0)
/** A shape in a picture has other colours than a box, and no space around it. */
const isShape = computed(() => 'fill' in one.value.styles)
const sizes = computed(() => (!isShape.value ? ['font-size', 'padding', 'margin'] : /^<t(ext|span)\b/.test(one.value.tag) ? ['font-size'] : []))
const mine = (name) => props.changes.find((c) => c.mark === one.value.mark && c.name === name)?.value

/** The own words of the element, or null if they cannot be changed here. */
const words = ref(null)
/** What was typed into the fields for this element, also what makes no sense and is no change yet. */
const typed = reactive({})
watch(one, () => {
  for (const name of Object.keys(typed)) delete typed[name]
  const own = canChange.value ? wordsOf(props.source, one.value.mark) : null
  const shown = own !== null && (mine('words') ?? own).replace(/\s+/g, ' ').trim().slice(0, 200)
  // Different words on the screen mean that a script put them there.
  words.value = shown === one.value?.text ? own : null
}, { immediate: true })

const now = (name) => typed[name] ?? mine(name) ?? one.value.styles[name] ?? ''
const wrong = (name) => typed[name] !== undefined && !CSS.supports(name, withUnit(typed[name]))
const color = (name) => {
  const hex = mine(name) ?? toHex(one.value.styles[name] ?? '')
  return /^#[\da-f]{6}$/i.test(hex) ? hex : ''
}
const change = (name, value) => emit('change', { mark: one.value.mark, selector: one.value.selector, name, value })
function set(name, value) {
  typed[name] = value
  if (!wrong(name)) change(name, withUnit(value))
}
</script>

<template>
  <div class="pointed">
    <template v-if="one">
      <p v-if="!canChange" class="muted">{{ t('byScript') }}</p>
      <template v-else>
        <Field v-if="words !== null" v-slot="{ id }" :label="t('words')">
          <textarea :id="id" class="input" rows="2" :value="mine('words') ?? words" @input="change('words', $event.target.value)" />
        </Field>
        <div class="pairs">
          <Field v-for="name in isShape ? ['fill', 'stroke'] : ['color', 'background-color']" :key="name" v-slot="{ id }" :label="t(FIELDS[name])">
            <span class="color">
              <input :id="id" type="color" :value="color(name) || '#ffffff'" @input="set(name, $event.target.value)" />
              <span class="caption muted numbers">{{ color(name) || '–' }}</span>
            </span>
          </Field>
          <Field v-for="name in sizes" :key="name" v-slot="{ id, invalid }" :label="t(FIELDS[name])" :error="wrong(name) ? t('wrongValue') : ''">
            <input :id="id" class="input numbers" :value="now(name)" :aria-invalid="invalid" spellcheck="false" @input="set(name, $event.target.value)" />
          </Field>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
.pointed {
  display: grid;
  gap: var(--space-12);
  grid-template-columns: minmax(0, 1fr);
}

.pairs {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  align-items: start;
  gap: var(--space-12);
}

.color {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

input[type='color'] {
  width: 48px;
  height: var(--control-medium);
  padding: var(--space-4);
  border: 0;
  --line: var(--color-border-control);
  border-radius: var(--radius-8);
  background: var(--color-canvas);
}

input[type='color']:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}
</style>
