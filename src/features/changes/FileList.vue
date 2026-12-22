<script setup lang="ts">
import { computed, ref } from "vue";
import VirtualRows from "../../shared/ui/VirtualRows.vue";

export interface FileEntry {
  id: number;
  path: string;
  originalPath: string | null;
  status: string;
  submodule?: boolean;
  index?: string | null;
  worktree?: string | null;
  untracked?: boolean;
  conflict?: boolean;
}
const props = defineProps<{
  files: FileEntry[];
  label: string;
  selected: number | null;
  listId: string;
  fill?: boolean;
}>();
const emit = defineEmits<{ select: [id: number] }>();
const viewport = ref<InstanceType<typeof VirtualRows>>();
const active = ref(0);
const activeDescendant = computed(() =>
  viewport.value?.contains(active.value)
    ? `${props.listId}-${active.value}`
    : undefined,
);
const statuses: Record<string, string> = {
  A: "Added",
  M: "Modified",
  D: "Deleted",
  R: "Renamed",
  C: "Copied",
  T: "Type changed",
  U: "Unmerged",
  "?": "Untracked",
};
function select(index: number) {
  const file = props.files[index];
  if (file) emit("select", file.id);
}
function move(event: KeyboardEvent) {
  if (event.key === "ArrowDown")
    active.value = Math.min(active.value + 1, props.files.length - 1);
  else if (event.key === "ArrowUp")
    active.value = Math.max(active.value - 1, 0);
  else if (event.key === "Home") active.value = 0;
  else if (event.key === "End") active.value = props.files.length - 1;
  else if (event.key === "Enter" || event.key === " ") select(active.value);
  else return;
  event.preventDefault();
  viewport.value?.reveal(active.value);
}
</script>

<template>
  <VirtualRows
    v-if="files.length"
    ref="viewport"
    :count="files.length"
    :row-height="42"
    :class="['files', { 'files-fill': fill }]"
    role="listbox"
    tabindex="0"
    :aria-label="label"
    :aria-activedescendant="activeDescendant"
    @keydown="move"
  >
    <template #default="{ index }">
      <div
        v-if="files[index]"
        :id="`${listId}-${index}`"
        role="option"
        :aria-selected="selected === files[index].id"
        :aria-posinset="index + 1"
        :aria-setsize="files.length"
        :data-active="active === index"
        class="file-row"
        :title="
          files[index].originalPath
            ? `${files[index].originalPath} → ${files[index].path}`
            : files[index].path
        "
        @click="
          active = index;
          viewport?.focus();
          select(index);
        "
      >
        <span
          class="file-status"
          :data-status="files[index].status"
          :aria-label="statuses[files[index].status]"
          >{{ files[index].status }}</span
        >
        <div class="file-name">
          <bdi>{{ files[index].path.split("/").at(-1) }}</bdi>
          <small
            v-if="files[index].originalPath || files[index].path.includes('/')"
            ><bdi>{{
              files[index].originalPath
                ? `${files[index].originalPath} → ${files[index].path}`
                : files[index].path
            }}</bdi></small
          >
        </div>
        <small v-if="files[index].submodule">Submódulo</small>
      </div>
    </template>
  </VirtualRows>
</template>

<style scoped>
.file-row {
  display: flex;
  height: 42px;
  align-items: center;
  gap: 10px;
  padding: 0 12px;
  cursor: pointer;
  border-bottom: 1px solid var(--line);
}
.files {
  max-height: 294px;
}
.files-fill {
  flex: 1;
  max-height: none;
}
.file-row:hover,
.file-row[aria-selected="true"] {
  background: var(--selection);
}
.files:focus-visible .file-row[data-active="true"] {
  box-shadow: inset 0 0 0 2px var(--accent);
}
.file-status {
  display: grid;
  place-items: center;
  flex: none;
  width: 23px;
  height: 23px;
  border: 1px solid currentColor;
  border-radius: 5px;
  color: var(--accent);
  font:
    600 11px ui-monospace,
    monospace;
}
.file-status[data-status="A"],
.file-status[data-status="?"] {
  color: var(--added-ink);
}
.file-status[data-status="D"],
.file-status[data-status="U"] {
  color: var(--danger);
}
.file-name {
  display: grid;
  flex: 1;
  min-width: 0;
  line-height: 1.25;
}
.file-name bdi,
.file-name small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
small {
  color: var(--muted);
  font-size: 11px;
}
</style>
