<script setup lang="ts">
import { computed, ref } from "vue";
import type { CommitRow } from "../../shared/ipc/repository";
import VirtualRows from "../../shared/ui/VirtualRows.vue";
import { extendGraph } from "./graph";

const props = defineProps<{
  rows: readonly CommitRow[];
  selected: string | null;
}>();
const emit = defineEmits<{ select: [id: string] }>();
const viewport = ref<InstanceType<typeof VirtualRows>>();
const active = ref(0);
const graphState = computed(
  (previous?: {
    source: readonly CommitRow[];
    graph: ReturnType<typeof extendGraph>;
  }) => {
    const source = props.rows;
    const append =
      previous &&
      source.length >= previous.source.length &&
      source[0] === previous.source[0];
    const graph = extendGraph(
      append ? previous.graph : { rows: [], lanes: [], width: 1, nextColor: 0 },
      append ? source.slice(previous.source.length) : source,
    );
    return { source, graph };
  },
);
const graph = computed(() => graphState.value.graph);
const colors = [
  "var(--accent)",
  "var(--graph-teal)",
  "var(--graph-orange)",
  "var(--graph-blue)",
  "var(--graph-pink)",
];
const laneX = (lane: number) => lane * 13 + 10;
const width = computed(() => graph.value.width * 13 + 8);
const activeId = computed(() =>
  viewport.value?.contains(active.value)
    ? `history-${active.value}`
    : undefined,
);
const formatter = new Intl.DateTimeFormat("es", {
  month: "short",
  day: "numeric",
});
function shortDate(date: string) {
  const value = new Date(date);
  return Number.isNaN(value.getTime()) ? date : formatter.format(value);
}
function navigate(event: KeyboardEvent) {
  const last = props.rows.length - 1;
  switch (event.key) {
    case "ArrowDown":
      active.value = Math.min(active.value + 1, last);
      break;
    case "ArrowUp":
      active.value = Math.max(active.value - 1, 0);
      break;
    case "Home":
      active.value = 0;
      break;
    case "End":
      active.value = last;
      break;
    case "Enter":
    case " ": {
      const row = props.rows[active.value];
      if (row) emit("select", row.id);
      break;
    }
    default:
      return;
  }
  event.preventDefault();
  viewport.value?.reveal(active.value);
}
function select(index: number, id: string, focus = false) {
  active.value = index;
  viewport.value?.reveal(index);
  if (focus) viewport.value?.focus();
  emit("select", id);
}
function reveal(id: string) {
  const index = props.rows.findIndex((row) => row.id === id);
  if (index === -1) return;
  active.value = index;
  viewport.value?.reveal(index);
  viewport.value?.focus();
}
defineExpose({ reveal, focus: () => viewport.value?.focus() });
</script>

<template>
  <VirtualRows
    ref="viewport"
    class="history-list"
    :count="rows.length"
    :row-height="42"
    role="listbox"
    aria-label="Grafo de commits"
    tabindex="0"
    :aria-activedescendant="activeId"
    @keydown="navigate"
  >
    <template #default="{ index }">
      <div
        v-if="rows[index] && graph.rows[index]"
        :id="`history-${index}`"
        role="option"
        :aria-selected="selected === rows[index].id"
        :aria-posinset="index + 1"
        :aria-setsize="rows.length"
        class="commit-row"
        :data-active="index === active"
        :style="{ minWidth: `${width + 160}px` }"
        @click="select(index, rows[index].id, true)"
      >
        <svg
          aria-hidden="true"
          :width="width"
          height="42"
          :viewBox="`0 0 ${width} 42`"
        >
          <path
            v-for="(segment, key) in graph.rows[index].segments"
            :key="key"
            :d="
              segment.part === 'top'
                ? `M ${laneX(segment.from)} 0 V 21`
                : `M ${laneX(segment.from)} 21 C ${laneX(segment.from)} 32 ${laneX(segment.to)} 30 ${laneX(segment.to)} 42`
            "
            :stroke="colors[segment.color % colors.length]"
            fill="none"
            :stroke-width="selected === rows[index].id ? 2.5 : 1.5"
          />
          <circle
            :cx="laneX(graph.rows[index].lane)"
            cy="21"
            :r="selected === rows[index].id ? 5 : 4"
            :fill="colors[graph.rows[index].color % colors.length]"
            stroke="var(--panel)"
            stroke-width="1"
          />
        </svg>
        <span class="commit-summary">
          <span class="commit-subject" :title="rows[index].subject"
            ><bdi>{{ rows[index].subject || "Sin asunto" }}</bdi></span
          >
          <span class="commit-author" :title="rows[index].author"
            ><bdi>{{ rows[index].author || "Autor desconocido" }}</bdi></span
          >
        </span>
        <span
          v-if="rows[index].refs.length"
          class="ref-chip"
          :title="rows[index].refs.join(' · ')"
          ><bdi>{{ rows[index].refs.join(" · ") }}</bdi></span
        >
        <span v-if="rows[index].shallow" class="ref-chip"
          >Límite superficial</span
        >
        <span class="sr-only">{{ rows[index].parents.length }} padres</span>
        <code>{{ rows[index].id.slice(0, 7) }}</code>
        <time :datetime="rows[index].date">{{
          shortDate(rows[index].date)
        }}</time>
      </div>
    </template>
  </VirtualRows>
</template>

<style scoped>
.history-list {
  flex: 1;
  container-type: inline-size;
}
.commit-row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 42px;
  padding: 0 12px 0 4px;
  border-bottom: 1px solid var(--line);
  cursor: pointer;
  overflow: hidden;
}
.commit-row:hover {
  background: var(--canvas);
}
.commit-row[aria-selected="true"] {
  background: var(--selection);
  box-shadow: inset 3px 0 var(--accent);
}
.history-list:focus-visible .commit-row[data-active="true"] {
  box-shadow: inset 0 0 0 2px var(--accent);
}
.commit-row svg,
.commit-row code,
.commit-row time {
  flex: none;
}
.commit-summary {
  display: flex;
  align-items: baseline;
  gap: 12px;
  min-width: 0;
  flex: 1;
}
.commit-author {
  margin-left: auto;
  max-width: 45%;
  flex: none;
  font-size: 12px;
  color: var(--muted);
}
.commit-subject,
.commit-author,
.ref-chip {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.ref-chip {
  max-width: 24%;
  color: var(--accent);
  background: var(--selection);
  border: 1px solid var(--line);
  padding: 1px 5px;
  border-radius: 5px;
  font-size: 11px;
}
code,
time {
  color: var(--muted);
  font-size: 11px;
}
@container (max-width: 480px) {
  .commit-summary {
    flex-direction: column;
    align-items: stretch;
    gap: 0;
    line-height: 1.3;
  }
  .commit-author {
    margin-left: 0;
    max-width: 100%;
  }
}
@container (max-width: 360px) {
  time {
    display: none;
  }
}
</style>
