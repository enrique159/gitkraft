<script setup lang="ts">
import { nextTick, ref } from "vue";
import type { CommitRow } from "../../shared/ipc/repository";
import VirtualRows from "../../shared/ui/VirtualRows.vue";
import AppIcon from "../../shared/ui/AppIcon.vue";
import SearchMatch from "./SearchMatch.vue";

const props = defineProps<{
  rows: readonly CommitRow[];
  term: string;
  selected: string | null;
}>();
const emit = defineEmits<{ select: [id: string]; reveal: [id: string] }>();
const viewport = ref<InstanceType<typeof VirtualRows>>();
async function focusRow(index: number) {
  if (!props.rows[index]) return;
  viewport.value?.reveal(index);
  await nextTick();
  document.getElementById("match-" + index)?.focus();
}
defineExpose({ focusRow });
function matchingRef(row: CommitRow) {
  return row.refs.find((name) => name.toLocaleLowerCase().includes(props.term));
}
function shortId(id: string) {
  const position = id.indexOf(props.term);
  if (position < 0 || position + props.term.length <= 7) return id.slice(0, 7);
  return (
    (position ? "…" : "") +
    id.slice(position, position + Math.max(7, props.term.length))
  );
}
</script>

<template>
  <VirtualRows
    ref="viewport"
    class="results"
    :count="rows.length"
    :row-height="60"
    role="list"
    aria-label="Resultados de búsqueda"
  >
    <template #default="{ index }">
      <div
        v-if="rows[index]"
        class="result"
        role="listitem"
        :aria-posinset="index + 1"
        :aria-setsize="rows.length"
        :data-selected="selected === rows[index].id"
        @keydown.down.prevent="focusRow(index + 1)"
        @keydown.up.prevent="focusRow(index - 1)"
        @keydown.home.prevent="focusRow(0)"
        @keydown.end.prevent="focusRow(rows.length - 1)"
      >
        <button
          :id="'match-' + index"
          class="result-main"
          :aria-current="selected === rows[index].id || undefined"
          :title="rows[index].subject"
          @click="emit('select', rows[index].id)"
        >
          <span class="subject"
            ><SearchMatch
              :text="rows[index].subject || 'Sin asunto'"
              :term="term"
          /></span>
          <span class="metadata">
            <code :title="rows[index].id"
              ><SearchMatch :text="shortId(rows[index].id)" :term="term"
            /></code>
            <span class="author" :title="rows[index].author"
              ><SearchMatch :text="rows[index].author" :term="term"
            /></span>
            <span
              v-if="matchingRef(rows[index])"
              class="reference"
              :title="matchingRef(rows[index])"
              ><SearchMatch :text="matchingRef(rows[index]) ?? ''" :term="term"
            /></span>
          </span>
        </button>
        <button
          class="reveal"
          title="Ver en el grafo"
          :aria-label="`Ver ${rows[index].id.slice(0, 7)} en el grafo`"
          @click="emit('reveal', rows[index].id)"
        >
          <AppIcon name="branch" /> <span>Ver en el grafo</span>
        </button>
      </div>
    </template>
  </VirtualRows>
</template>

<style scoped>
.results {
  flex: 1;
  container-type: inline-size;
}
.result {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 60px;
  padding: 0 12px;
  border-bottom: 1px solid var(--line);
}
.result:hover {
  background: var(--canvas);
}
.result[data-selected="true"] {
  background: var(--selection);
  box-shadow: inset 3px 0 var(--accent);
}
.result-main {
  flex: 1;
  min-width: 0;
  flex-direction: column;
  align-items: stretch;
  gap: 3px;
  color: var(--ink);
  text-align: left;
  border-radius: 3px;
}
.result-main:focus-visible {
  outline-width: 2px;
  outline-offset: 2px;
}
.subject,
.author,
.reference,
code {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.subject {
  font-weight: 500;
  font-size: 13px;
}
.metadata {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--muted);
}
code {
  flex: none;
  max-width: 45%;
  font-size: 11px;
}
.reference {
  color: var(--accent);
}
.reveal {
  gap: 4px;
  font-size: 11px;
  color: var(--accent);
  padding: 6px;
}
.reveal svg {
  width: 15px;
  height: 15px;
}
.reveal:hover,
.reveal:focus-visible {
  background: var(--selection);
}
@container (max-width: 360px) {
  .reveal span {
    display: none;
  }
}
</style>
