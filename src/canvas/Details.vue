<script setup>
// Size, colour, text and arrangement of the selection. Every change goes through the same steps as those of the model.
import {
  AlignCenterHorizontal, AlignCenterVertical, AlignEndHorizontal, AlignEndVertical, AlignStartHorizontal, AlignStartVertical,
} from '../ui/icons.js'
import { computed } from 'vue'
import Button from '../ui/Button.vue'
import Field from '../ui/Field.vue'
import Select from '../ui/Select.vue'
import ColourField from './ColourField.vue'
import NumberField from './NumberField.vue'
import { runSteps } from './steps.js'
import { colourOf } from './values.js'
import { t } from './words.js'

const props = defineProps({ session: { type: Object, required: true } })
const { editor } = props.session
const { state } = editor
const ALIGN = [
  ['alignLeft', AlignStartVertical, 'horizontal', 'min'], ['alignCenter', AlignCenterVertical, 'horizontal', 'center'],
  ['alignRight', AlignEndVertical, 'horizontal', 'max'], ['alignTop', AlignStartHorizontal, 'vertical', 'min'],
  ['alignMiddle', AlignCenterHorizontal, 'vertical', 'center'], ['alignBottom', AlignEndHorizontal, 'vertical', 'max'],
]
const LAYOUTS = { NONE: 'none', HORIZONTAL: 'row', VERTICAL: 'column' }
const PLACES = { MIN: 'start', CENTER: 'center', MAX: 'end', SPACE_BETWEEN: 'between', STRETCH: 'stretch', LEFT: 'start', RIGHT: 'end' }

const nodes = computed(() => {
  state.sceneVersion
  return [...state.selectedIds].map((id) => editor.graph.getNode(id)).filter(Boolean)
})
const round = (value) => Math.round(value * 100) / 100
/** What all of them have in common, or null. */
function shared(read) {
  const [first, ...others] = nodes.value.map(read)
  return others.every((value) => value === first) ? first : null
}
const all = (check) => nodes.value.every(check)

const parentOf = (node) => editor.graph.getNode(node.parentId)
const arranged = (node) => !!parentOf(node) && parentOf(node).type !== 'CANVAS' && parentOf(node).layoutMode !== 'NONE'
const hasLayout = (node) => !['NONE', undefined].includes(node.layoutMode)

/** "fixed", "fit" (as large as what is inside) or "fill" (as large as the frame allows). */
function sizing(node, axis) {
  const wide = axis === 'width'
  if (arranged(node)) {
    const along = wide === (parentOf(node).layoutMode === 'HORIZONTAL')
    if (along ? node.layoutGrow > 0 : node.layoutAlignSelf === 'STRETCH') return 'fill'
  }
  if (node.type === 'TEXT') return node.textAutoResize === 'WIDTH_AND_HEIGHT' || (!wide && node.textAutoResize === 'HEIGHT') ? 'fit' : 'fixed'
  if (!hasLayout(node)) return 'fixed'
  return node[wide === (node.layoutMode === 'HORIZONTAL') ? 'primaryAxisSizing' : 'counterAxisSizing'] === 'HUG' ? 'fit' : 'fixed'
}

const now = computed(() => ({
  x: shared((n) => round(n.x)),
  y: shared((n) => round(n.y)),
  width: shared((n) => round(n.width)),
  height: shared((n) => round(n.height)),
  widthMode: shared((n) => sizing(n, 'width')),
  heightMode: shared((n) => sizing(n, 'height')),
  fill: shared((n) => colourOf(n.fills)) ?? 'mixed',
  stroke: shared((n) => colourOf(n.strokes)) ?? 'mixed',
  stroke_width: shared((n) => round(n.strokes[0]?.weight ?? 0)),
  radius: shared((n) => round(n.cornerRadius)),
  opacity: shared((n) => Math.round(n.opacity * 100)),
  text: shared((n) => n.text),
  font_size: shared((n) => round(n.fontSize ?? 0)),
  font_weight: shared((n) => n.fontWeight),
  text_align: shared((n) => PLACES[n.textAlignHorizontal]),
  layout: shared((n) => LAYOUTS[n.layoutMode]),
  gap: shared((n) => round(n.itemSpacing ?? 0)),
  padding: shared((n) => (n.paddingTop === n.paddingBottom && n.paddingLeft === n.paddingRight && n.paddingTop === n.paddingLeft ? round(n.paddingTop ?? 0) : null)),
  justify: shared((n) => PLACES[n.primaryAxisAlign]),
  align: shared((n) => PLACES[n.counterAxisAlign]),
}))
const is = computed(() => ({
  text: all((n) => n.type === 'TEXT'),
  frame: all((n) => ['FRAME', 'COMPONENT', 'INSTANCE'].includes(n.type)),
  laidOut: all(hasLayout),
  arranged: all(arranged),
  round: all((n) => ['FRAME', 'COMPONENT', 'INSTANCE', 'RECTANGLE'].includes(n.type)),
  loose: nodes.value.length > 1 ? !nodes.value.some(arranged) : !arranged(nodes.value[0]) && parentOf(nodes.value[0])?.type !== 'CANVAS',
}))
const modes = computed(() => ['fixed', ...(is.value.text || is.value.laidOut ? ['fit'] : []), ...(is.value.arranged ? ['fill'] : [])])

// Changes in one go, such as those of a colour picker that is open, are one step for undo.
let go = 0
const done = () => go++

function set(values) {
  const steps = nodes.value.map(({ id }) => ({ do: 'set', id, ...values }))
  runSteps(editor, steps, `details:${go}:${Object.keys(values)}:${[...state.selectedIds]}`, { person: true })
  if (is.value.text) editor.loadFontsForNodes([...state.selectedIds])
}
function setOnce(values) {
  done()
  set(values)
}
/** Keeps how much one can see through a colour. */
function paint(key, colour) {
  const [first] = nodes.value[0][key === 'fill' ? 'fills' : 'strokes']
  const through = first?.opacity ?? 1
  set({ [key]: colour === 'none' || through === 1 ? colour : colour + Math.round(through * 255).toString(16).padStart(2, '0') })
}
const setMode = (axis, mode) => setOnce({ [axis]: mode === 'fixed' ? now.value[axis] ?? nodes.value[0][axis] : mode })
</script>

<template>
  <section class="details" :aria-label="t('details')">
    <p v-if="!nodes.length" class="muted">{{ t('nothing') }}</p>
    <template v-else>
      <div v-if="is.loose" class="aligns" role="group" :aria-label="t('align')">
        <Button v-for="[key, icon, axis, side] in ALIGN" :key="key" kind="quiet" :icon="icon" :label="t(key)" @click="editor.alignNodes([...state.selectedIds], axis, side)" />
      </div>

      <div class="two">
        <template v-if="!is.arranged">
          <NumberField :label="t('x')" :value="now.x" @change="set({ x: $event })" @done="done" />
          <NumberField :label="t('y')" :value="now.y" @change="set({ y: $event })" @done="done" />
        </template>
        <div v-for="axis in ['width', 'height']" :key="axis" class="size">
          <NumberField :label="t(axis)" :value="now[axis]" :least="1" @change="set({ [axis]: $event })" @done="done" />
          <Select v-if="modes.length > 1" :model-value="now[`${axis}Mode`]" :aria-label="t('sizeOf', { name: t(axis) })" @update:model-value="setMode(axis, $event)">
            <option v-for="mode in modes" :key="mode" :value="mode" :disabled="is.text && axis === 'height' && mode === 'fixed'">{{ t(mode) }}</option>
          </Select>
        </div>
      </div>

      <template v-if="is.text">
        <hr />
        <Field v-slot="{ id }" :label="t('content')">
          <textarea :id="id" class="input" rows="3" :value="now.text" :placeholder="now.text === null ? t('mixed') : ''" @change="setOnce({ text: $event.target.value })" />
        </Field>
        <div class="two">
          <NumberField :label="t('font_size')" :value="now.font_size" :least="1" :most="1000" @change="set({ font_size: $event })" @done="done" />
          <label>
            <span class="caption muted">{{ t('font_weight') }}</span>
            <Select :model-value="now.font_weight" @update:model-value="setOnce({ font_weight: $event })">
              <option v-for="weight in [400, 500, 600, 700]" :key="weight" :value="weight">{{ t(`w${weight}`) }}</option>
              <option v-if="now.font_weight && ![400, 500, 600, 700].includes(now.font_weight)" :value="now.font_weight">{{ now.font_weight }}</option>
            </Select>
          </label>
          <label>
            <span class="caption muted">{{ t('textAlign') }}</span>
            <Select :model-value="now.text_align" @update:model-value="setOnce({ align: $event })">
              <option v-for="place in ['start', 'center', 'end']" :key="place" :value="place">{{ t(place) }}</option>
            </Select>
          </label>
        </div>
      </template>

      <template v-if="is.frame">
        <hr />
        <label>
          <span class="caption muted">{{ t('layout') }}</span>
          <Select :model-value="now.layout" @update:model-value="setOnce({ layout: $event })">
            <option value="none">{{ t('layoutNone') }}</option>
            <option value="row">{{ t('row') }}</option>
            <option value="column">{{ t('column') }}</option>
          </Select>
        </label>
        <div v-if="is.laidOut" class="two">
          <NumberField :label="t('gap')" :value="now.gap" :least="0" @change="set({ gap: $event })" @done="done" />
          <NumberField :label="t('padding')" :value="now.padding" :least="0" @change="set({ padding: $event })" @done="done" />
          <label v-for="[key, name, places] in [['justify', 'justify', ['start', 'center', 'end', 'between']], ['align', 'across', ['start', 'center', 'end', 'stretch']]]" :key="key">
            <span class="caption muted">{{ t(name) }}</span>
            <Select :model-value="now[key]" @update:model-value="setOnce({ [key]: $event })">
              <option v-for="place in places" :key="place" :value="place">{{ t(place) }}</option>
            </Select>
          </label>
        </div>
      </template>

      <hr />
      <ColourField :label="t(is.text ? 'textColour' : 'colour')" :value="now.fill" @change="paint('fill', $event)" @done="done" />
      <ColourField :label="t('stroke')" :value="now.stroke" @change="paint('stroke', $event)" @done="done" />
      <div class="two">
        <NumberField v-if="now.stroke !== 'none'" :label="t('stroke_width')" :value="now.stroke_width" :least="0" @change="set({ stroke_width: $event })" @done="done" />
        <NumberField v-if="is.round" :label="t('radius')" :value="now.radius" :least="0" @change="set({ radius: $event })" @done="done" />
        <NumberField :label="t('opacity')" :value="now.opacity" :least="0" :most="100" @change="set({ opacity: `${$event / 100}` })" @done="done" />
      </div>
    </template>
  </section>
</template>

<style scoped>
.details {
  display: grid;
  align-content: start;
  gap: var(--space-12);
  padding: var(--space-12);
}

.aligns {
  display: flex;
  justify-content: space-between;
}

.two {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-8);
}

.size,
label {
  display: grid;
  align-content: start;
  gap: var(--space-4);
}

hr {
  width: 100%;
  height: 1px;
  margin: 0;
  border: 0;
  background: var(--color-border);
}

.details {
  --side: var(--space-8);
}

textarea.input {
  padding-inline: var(--space-8);
}
</style>
