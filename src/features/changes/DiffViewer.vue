<script setup lang="ts">
import { computed, ref } from "vue";
import type { Diff, HunkAction } from "../../shared/ipc/repository";
import VirtualRows from "../../shared/ui/VirtualRows.vue";
import { diffLines, pairLines } from "./diff-lines";

const props = defineProps<{
  diff: Diff;
  base: string;
  target: string;
  loading: boolean;
  hunkActions?: HunkAction[];
}>();
defineEmits<{ expand: []; hunk: [id: string, action: HunkAction] }>();
const actionLabel: Record<HunkAction, string> = {
  stage: "Preparar",
  unstage: "Retirar",
  discard: "Descartar",
};
const layout = ref<"unified" | "split">("unified");
const lines = computed(() => diffLines(props.diff));
const pairs = computed(() => pairLines(lines.value));
const split = computed(
  () => layout.value === "split" && props.diff.kind === "patch",
);
const lineCount = computed(() =>
  split.value ? pairs.value.length : lines.value.length,
);
const special = computed(
  () =>
    ({
      binary: "Archivo binario",
      symlink: "Destino del enlace simbólico",
      unsupported: "Tipo de archivo sin vista previa",
      conflict: "Comparación combinada del conflicto",
    })[props.diff.kind as "binary" | "symlink" | "unsupported" | "conflict"],
);
const lineLimit = 8_192;
const longLines = computed(() =>
  lines.value.some((line) => line.text.length > lineLimit),
);
const short = (text: string) =>
  text.length > lineLimit ? text.slice(0, lineLimit) + "…" : text;
</script>

<template>
  <div class="diff-viewer">
    <div class="diff-toolbar">
      <div class="diff-comparison">
        <bdi>{{ base }}</bdi><span aria-hidden="true">→</span
        ><bdi>{{ target }}</bdi>
      </div>
      <div
        v-if="diff.kind === 'patch' && lineCount"
        class="diff-layout"
        role="group"
        aria-label="Distribución del diff"
      >
        <button
          :aria-pressed="layout === 'unified'"
          @click="layout = 'unified'"
        >
          Unificado
        </button>
        <button :aria-pressed="layout === 'split'" @click="layout = 'split'">
          Lado a lado
        </button>
      </div>
    </div>
    <div v-if="diff.hunks.length && hunkActions?.length" class="hunk-actions">
      <div
        v-for="(hunk, index) in diff.hunks"
        :key="hunk.id"
        class="hunk-action-row"
      >
        <span>Fragmento {{ index + 1 }}</span>
        <button
          v-for="action in hunkActions"
          :key="action"
          class="control"
          :aria-label="`${actionLabel[action]} fragmento ${index + 1}`"
          :disabled="loading"
          @click="$emit('hunk', hunk.id, action)"
        >
          {{ actionLabel[action] }}
        </button>
      </div>
    </div>
    <div v-if="special" class="diff-notice">{{ special }}</div>
    <p v-if="!lineCount && !special" class="panel-message">
      {{
        diff.kind === "untracked"
          ? "Archivo vacío."
          : "Sin diferencias de contenido."
      }}
    </p>
    <div v-if="split" class="split-labels">
      <span>{{ base }}</span><span>{{ target }}</span>
    </div>
    <VirtualRows
      v-if="lineCount"
      :key="String(split)"
      class="diff-lines"
      :count="lineCount"
      :row-height="24"
      role="region"
      tabindex="0"
      aria-label="Líneas del diff"
    >
      <template #default="{ index }">
        <template v-if="split && pairs[index]">
          <div v-if="pairs[index].note" class="code-row note">
            <code>{{ short(pairs[index].note!.text) }}</code>
          </div>
          <div v-else class="split-row">
            <div
              v-for="side in ['left', 'right'] as const"
              :key="side"
              class="code-row"
              :class="pairs[index][side]?.kind"
            >
              <template v-if="pairs[index][side]">
                <span
                  class="line-numbers"
                  :aria-label="`Línea ${side === 'left' ? 'base' : 'nueva'} ${side === 'left' ? pairs[index][side]!.old : pairs[index][side]!.next}`"
                  >{{
                    side === "left"
                      ? pairs[index][side]!.old
                      : pairs[index][side]!.next
                  }}</span
                >
                <span
                  class="line-sign"
                  :aria-label="
                    pairs[index][side]?.kind === 'added'
                      ? 'Añadida'
                      : pairs[index][side]?.kind === 'removed'
                        ? 'Eliminada'
                        : undefined
                  "
                  >{{
                    pairs[index][side]?.kind === "added"
                      ? "+"
                      : pairs[index][side]?.kind === "removed"
                        ? "−"
                        : " "
                  }}</span
                >
                <code>{{ short(pairs[index][side]!.text) }}</code>
              </template>
            </div>
          </div>
        </template>
        <div
          v-else-if="lines[index]"
          class="code-row"
          :class="lines[index].kind"
        >
          <template v-if="lines[index].kind !== 'note'">
            <span
              class="line-numbers"
              :aria-label="
                lines[index].old ? `Línea base ${lines[index].old}` : undefined
              "
              >{{ lines[index].old }}</span
            >
            <span
              class="line-numbers"
              :aria-label="
                lines[index].next
                  ? `Línea nueva ${lines[index].next}`
                  : undefined
              "
              >{{ lines[index].next }}</span
            >
            <span
              class="line-sign"
              :aria-label="
                lines[index].kind === 'added'
                  ? 'Añadida'
                  : lines[index].kind === 'removed'
                    ? 'Eliminada'
                    : undefined
              "
              >{{
                lines[index].kind === "added"
                  ? "+"
                  : lines[index].kind === "removed"
                    ? "−"
                    : " "
              }}</span
            >
          </template>
          <code>{{ short(lines[index].text) }}</code>
        </div>
      </template>
    </VirtualRows>
    <div
      v-if="
        diff.kind === 'untracked' &&
        diff.text &&
        !diff.truncated &&
        !diff.text.endsWith('\n')
      "
      class="diff-notice"
    >
      Sin salto de línea final
    </div>
    <div v-if="diff.truncated || longLines" class="diff-notice diff-limit">
      <span>{{
        diff.truncated
          ? "Vista previa limitada por tamaño o número de líneas."
          : "Las líneas muy largas se abrevian."
      }}</span>
      <button
        v-if="diff.canExpand"
        class="control"
        :disabled="loading"
        @click="$emit('expand')"
      >
        {{ loading ? "Cargando…" : "Mostrar más" }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.diff-viewer {
  min-width: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}
.diff-toolbar,
.diff-comparison,
.diff-layout,
.diff-limit {
  display: flex;
  align-items: center;
  gap: 6px;
}
.diff-toolbar {
  flex-wrap: wrap;
  justify-content: space-between;
  background: var(--canvas);
  border-block: 1px solid var(--line);
  padding: 8px 12px;
}
.diff-comparison {
  font-size: 12px;
  color: var(--muted);
  overflow-wrap: anywhere;
}
.diff-comparison bdi {
  color: var(--ink);
}
.diff-layout {
  padding: 2px;
  background: var(--subtle);
  border-radius: 6px;
}
.diff-layout button {
  padding: 3px 6px;
  font-size: 11px;
}
.diff-layout button[aria-pressed="true"] {
  color: var(--accent);
  background: var(--panel);
}
.diff-lines {
  flex: 1 1 auto;
  min-height: 96px;
}
.code-row {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 24px;
  min-width: max-content;
  padding: 0 8px;
  font:
    12px/24px ui-monospace,
    monospace;
}
.code-row code {
  white-space: pre;
  font: inherit;
  tab-size: 4;
}
.line-numbers,
.line-sign {
  user-select: none;
  text-align: right;
  flex: none;
  color: var(--muted);
}
.line-numbers {
  width: 4ch;
}
.line-sign {
  width: 2ch;
}
.added {
  background: var(--diff-added);
}
.removed {
  background: var(--diff-removed);
}
.added .line-sign {
  color: var(--added-ink);
}
.removed .line-sign {
  color: var(--danger);
}
.note {
  background: var(--canvas);
  color: var(--muted);
}
.split-labels,
.split-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.split-labels span {
  padding: 3px 8px;
  color: var(--muted);
}
.split-row .code-row {
  min-width: 0;
  overflow-x: auto;
  scrollbar-width: none;
  border-right: 1px solid var(--line);
}
.diff-notice {
  padding: 8px 12px;
  color: var(--muted);
  font-size: 12px;
  border-block-end: 1px solid var(--line);
}
.diff-limit {
  justify-content: space-between;
}
.hunk-actions {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 12px;
  border-block-end: 1px solid var(--line);
}
.hunk-action-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  color: var(--muted);
  font-size: 12px;
}
.hunk-action-row > span {
  min-width: 7rem;
  color: var(--ink);
}
</style>
