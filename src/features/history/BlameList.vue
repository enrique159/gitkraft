<script setup lang="ts">
import { computed, ref } from "vue";
import type { BlameLine } from "../../shared/ipc/repository";
import VirtualRows from "../../shared/ui/VirtualRows.vue";

const props = defineProps<{ lines: readonly BlameLine[] }>();
const emit = defineEmits<{ select: [id: string] }>();
const viewport = ref<InstanceType<typeof VirtualRows>>();
const active = ref(0);
const activeId = computed(() =>
  viewport.value?.contains(active.value)
    ? `blame-line-${active.value}`
    : undefined,
);
const dateFormatter = new Intl.DateTimeFormat("es", {
  month: "short",
  day: "numeric",
});

function date(timestamp: number) {
  const value = new Date(timestamp * 1000);
  return Number.isNaN(value.getTime()) ? "" : dateFormatter.format(value);
}

function navigate(event: KeyboardEvent) {
  if (!props.lines.length) return;
  switch (event.key) {
    case "ArrowDown":
      active.value = Math.min(active.value + 1, props.lines.length - 1);
      break;
    case "ArrowUp":
      active.value = Math.max(active.value - 1, 0);
      break;
    case "Home":
      active.value = 0;
      break;
    case "End":
      active.value = props.lines.length - 1;
      break;
    case "Enter": {
      const line = props.lines[active.value];
      if (line) emit("select", line.id);
      break;
    }
    default:
      return;
  }
  event.preventDefault();
  viewport.value?.reveal(active.value);
}
</script>

<template>
  <VirtualRows
    ref="viewport"
    class="blame-list"
    :count="lines.length"
    :row-height="44"
    role="listbox"
    aria-label="Autoría por línea"
    tabindex="0"
    :aria-activedescendant="activeId"
    @keydown="navigate"
  >
    <template #default="{ index }">
      <div
        v-if="lines[index]"
        :id="`blame-line-${index}`"
        class="blame-row"
        role="option"
        :aria-selected="index === active"
        :aria-posinset="index + 1"
        :aria-setsize="lines.length"
        @click="
          active = index;
          emit('select', lines[index].id);
        "
      >
        <code class="blame-number">{{ lines[index].line }}</code>
        <span class="blame-content"
          ><bdi>{{ lines[index].content }}</bdi></span
        >
        <span class="blame-meta" :title="lines[index].author">
          <bdi>{{ lines[index].author }}</bdi> ·
          {{ date(lines[index].timestamp) }}
        </span>
        <code class="blame-commit">{{ lines[index].id.slice(0, 7) }}</code>
      </div>
    </template>
  </VirtualRows>
</template>

<style scoped>
.blame-list {
  height: min(42vh, 420px);
  margin: 8px 0;
  border: 1px solid var(--line);
  border-radius: 6px;
}
.blame-row {
  display: grid;
  grid-template-columns: 42px minmax(80px, 1fr) minmax(72px, 150px) 60px;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 8px;
  border-bottom: 1px solid var(--line);
  color: var(--ink);
  font-size: 12px;
  cursor: pointer;
}
.blame-row[aria-selected="true"] {
  background: var(--highlight);
}
.blame-number,
.blame-commit {
  color: var(--muted);
}
.blame-content,
.blame-meta {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.blame-meta {
  color: var(--muted);
}
</style>
