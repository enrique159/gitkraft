<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

const props = defineProps<{
  count: number;
  rowHeight: number;
  scrollRoot?: HTMLElement;
}>();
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
let observedRoot: HTMLElement | undefined;
let mounted = false;

function updateViewport() {
  const element = viewport.value;
  if (!element) return;
  const root = props.scrollRoot;
  if (root) {
    scroll.value =
      root.getBoundingClientRect().top - element.getBoundingClientRect().top;
    height.value = root.clientHeight;
  } else {
    scroll.value = element.scrollTop;
    height.value = element.clientHeight;
  }
}

function observeViewport() {
  observer?.disconnect();
  observedRoot?.removeEventListener("scroll", updateViewport);
  observer = undefined;
  observedRoot = props.scrollRoot;
  const element = viewport.value;
  if (!element) return;
  if (typeof ResizeObserver !== "undefined") {
    observer = new ResizeObserver(updateViewport);
    observer.observe(element);
    if (observedRoot) observer.observe(observedRoot);
  }
  if (observedRoot) {
    observedRoot.addEventListener("scroll", updateViewport, { passive: true });
  }
  updateViewport();
}

onMounted(() => {
  mounted = true;
  observeViewport();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  observedRoot?.removeEventListener("scroll", updateViewport);
});
watch(
  () => props.scrollRoot,
  () => {
    if (mounted) observeViewport();
  },
);

function reveal(index: number) {
  const element = viewport.value;
  if (!element) return;
  if (props.scrollRoot) {
    const root = props.scrollRoot;
    const top =
      element.getBoundingClientRect().top -
      root.getBoundingClientRect().top +
      index * props.rowHeight;
    const bottom = top + props.rowHeight;
    if (top < 0) root.scrollTop += top;
    else if (bottom > root.clientHeight)
      root.scrollTop += bottom - root.clientHeight;
    updateViewport();
    return;
  }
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
    :class="[
      'virtual-rows',
      { 'virtual-rows-external': !!scrollRoot },
    ]"
    @scroll="updateViewport"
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
.virtual-rows-external {
  overflow: visible;
}
.virtual-rows:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
</style>
