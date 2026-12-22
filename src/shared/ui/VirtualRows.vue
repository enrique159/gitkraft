<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

const props = defineProps<{ count: number; rowHeight: number }>();
const viewport = ref<HTMLElement>();
const scroll = ref(0);
const height = ref(500);
const buffer = 8;
const start = computed(() =>
  Math.max(
    0,
    Math.min(
      props.count - 1,
      Math.floor(scroll.value / props.rowHeight) - buffer,
    ),
  ),
);
const end = computed(() =>
  Math.min(
    props.count,
    Math.ceil((scroll.value + height.value) / props.rowHeight) + buffer,
  ),
);
const indices = computed(() =>
  Array.from(
    { length: end.value - start.value },
    (_, offset) => start.value + offset,
  ),
);
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (!viewport.value || typeof ResizeObserver === "undefined") return;
  observer = new ResizeObserver(([entry]) => {
    if (entry) height.value = entry.contentRect.height;
  });
  observer.observe(viewport.value);
});
onBeforeUnmount(() => observer?.disconnect());

function reveal(index: number) {
  const element = viewport.value;
  if (!element) return;
  const top = index * props.rowHeight;
  if (top < element.scrollTop) element.scrollTop = top;
  else if (top + props.rowHeight > element.scrollTop + height.value) {
    element.scrollTop = top + props.rowHeight - height.value;
  }
  scroll.value = element.scrollTop;
}
function contains(index: number) {
  return index >= start.value && index < end.value;
}
defineExpose({ reveal, contains, focus: () => viewport.value?.focus() });
</script>

<template>
  <div
    ref="viewport"
    class="virtual-rows"
    @scroll="scroll = ($event.target as HTMLElement).scrollTop"
  >
    <div :style="{ height: `${count * rowHeight}px` }">
      <div :style="{ transform: `translateY(${start * rowHeight}px)` }">
        <slot v-for="index in indices" :key="index" :index="index" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.virtual-rows {
  overflow: auto;
  min-height: 0;
  min-width: 0;
  overscroll-behavior: contain;
}
.virtual-rows:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
</style>
