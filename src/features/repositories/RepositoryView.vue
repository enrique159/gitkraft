<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import type { Repository } from "../../shared/ipc/repository";
import AppIcon from "../../shared/ui/AppIcon.vue";
import HistoryList from "../history/HistoryList.vue";
import FileList from "../changes/FileList.vue";
import DiffViewer from "../changes/DiffViewer.vue";
import { endpoints, useInspection } from "./useInspection";

const props = defineProps<{
  repository: Repository;
  opening: boolean;
  error: string;
}>();
defineEmits<{ open: []; close: [] }>();
const {
  view,
  status,
  statusBusy,
  statusError,
  statusAt,
  history,
  historyBusy,
  historyError,
  localSelection,
  localFile,
  groups,
  alternate,
  commitSelection,
  commit,
  commitBusy,
  commitError,
  commitFile,
  commitFileId,
  diff,
  diffBusy,
  diffError,
  refresh,
  readHistory,
  readCommit,
  selectLocal,
  expandDiff,
  retryDiff,
} = useInspection(props.repository.id, () => props.opening);
const inspector = ref<HTMLElement>();
const historyList = ref<InstanceType<typeof HistoryList>>();
const mobileDetail = ref(false);
const changesButton = ref<HTMLButtonElement>();
const historyButton = ref<HTMLButtonElement>();
const branch = computed(
  () =>
    status.value?.branch ??
    (status.value?.head
      ? `HEAD separado · ${status.value.head.slice(0, 7)}`
      : ""),
);
const time = new Intl.DateTimeFormat("es", { timeStyle: "medium" });
const comparison = computed<[string, string]>(() => {
  if (view.value === "history" && commit.value)
    return [
      commit.value.parent?.slice(0, 7) ?? "Árbol vacío",
      commit.value.id.slice(0, 7),
    ];
  if (localSelection.value?.side === "index" && !status.value?.head)
    return ["Árbol vacío", "Índice"];
  return localSelection.value ? endpoints[localSelection.value.side] : ["", ""];
});
const headline = computed(() =>
  view.value === "history" ? "Detalle del commit" : "Diferencias",
);
const selectedFile = computed(() =>
  view.value === "changes" ? localFile.value : commitFile.value,
);
const canInspect = computed(() =>
  view.value === "changes" ? !!localFile.value : !!commitSelection.value,
);
const pathCopied = ref(false);
const copyError = ref(false);

function showDetail() {
  pathCopied.value = false;
  copyError.value = false;
  mobileDetail.value = true;
  if (window.matchMedia?.("(max-width: 780px)").matches)
    void nextTick(() => inspector.value?.focus());
}
function back() {
  mobileDetail.value = false;
  void nextTick(() => {
    if (view.value === "history" && historyList.value)
      historyList.value.focus();
    else {
      const group =
        localSelection.value &&
        document.getElementById(`files-${localSelection.value.side}`);
      (group || changesButton.value)?.focus();
    }
  });
}
function chooseCommit(id: string) {
  showDetail();
  void readCommit(id);
}
function switchView(next: typeof view.value) {
  mobileDetail.value = false;
  view.value = next;
  void nextTick(() =>
    (next === "changes" ? changesButton.value : historyButton.value)?.focus(),
  );
}
function jumpToParent(id: string) {
  if (!history.value?.rows.some((row) => row.id === id)) return;
  historyList.value?.reveal(id);
}
async function copy(value: string) {
  try {
    await navigator.clipboard.writeText(value);
    pathCopied.value = true;
    copyError.value = false;
  } catch {
    copyError.value = true;
  }
}
</script>

<template>
  <main
    class="inspection"
    aria-labelledby="repo-name"
    :data-detail="mobileDetail && canInspect"
  >
    <div class="repo-bar">
      <div class="repo-identity">
        <div class="repository-icon"><AppIcon name="folder" /></div>
        <div>
          <h1 id="repo-name" :title="repository.root">
            <bdi>{{ repository.name }}</bdi>
          </h1>
          <div class="repo-context">
            <AppIcon name="branch" /><bdi>{{ branch || "Rama pendiente" }}</bdi>
            <span v-if="status && !status.head">· Sin commits</span>
            <span v-if="status?.operation" class="operation"
              >{{ status.operation }} en curso</span
            >
          </div>
        </div>
      </div>
      <div class="repo-actions">
        <button class="control" :aria-disabled="opening" @click="$emit('open')">
          <AppIcon name="folder" />Abrir repositorio
        </button>
        <button
          class="control"
          :aria-disabled="statusBusy && historyBusy"
          @click="refresh"
        >
          <AppIcon name="refresh" />Actualizar
        </button>
        <button
          class="icon-button"
          aria-label="Cerrar repositorio"
          title="Cerrar repositorio"
          :disabled="opening"
          @click="$emit('close')"
        >
          <AppIcon name="close" />
        </button>
      </div>
    </div>
    <p v-if="error" class="panel-message open-error" role="alert">
      {{ error }}
    </p>
    <div class="workbench">
      <nav aria-label="Vistas del repositorio" class="repo-nav">
        <button
          ref="changesButton"
          :aria-current="view === 'changes' ? 'page' : undefined"
          @click="switchView('changes')"
        >
          <AppIcon name="changes" /> Cambios
          <span
            v-if="status"
            class="count"
            :aria-label="`${status.files.length} archivos`"
            >{{ status.files.length }}</span
          >
        </button>
        <button
          ref="historyButton"
          :aria-current="view === 'history' ? 'page' : undefined"
          @click="switchView('history')"
        >
          <AppIcon name="branch" /> Historial
        </button>
      </nav>
      <section
        v-show="view === 'changes'"
        class="collection"
        aria-labelledby="changes-title"
      >
        <div class="panel-bar">
          <h2 id="changes-title">Cambios locales</h2>
          <span v-if="statusBusy" role="status">{{
            status ? "Actualizando…" : "Cargando…"
          }}</span>
        </div>
        <div class="collection-body">
          <p v-if="statusError" class="panel-message" role="alert">
            {{ statusError }}
            {{ status ? "Se muestra la última lectura." : "" }}
          </p>
          <div
            v-if="status && !status.files.length"
            class="panel-message empty-panel"
          >
            <AppIcon name="changes" /><strong>Sin cambios locales</strong>
            <button class="control" @click="switchView('history')">
              Ver historial
            </button>
          </div>
          <div
            v-for="group in groups.filter(({ files }) => files.length)"
            :key="group.side"
            class="file-group"
          >
            <h3>
              {{ group.label }}
              <span class="count">{{ group.files.length }}</span>
            </h3>
            <FileList
              :id="`files-${group.side}`"
              :label="group.label"
              :list-id="group.side"
              :files="group.files"
              :selected="
                localSelection?.side === group.side
                  ? (localFile?.id ?? null)
                  : null
              "
              @select="
                selectLocal(group.side, $event);
                showDetail();
              "
            />
          </div>
        </div>
        <div v-if="statusAt" class="panel-foot">
          Actualizado a las {{ time.format(statusAt) }}
        </div>
      </section>
      <section
        v-show="view === 'history'"
        class="collection"
        aria-labelledby="history-title"
      >
        <div class="panel-bar">
          <h2 id="history-title">Historial</h2>
          <span v-if="historyBusy" role="status">Cargando…</span
          ><span v-else-if="history?.rows.length"
            >{{ history.rows.length }} commits cargados</span
          >
        </div>
        <p v-if="historyError" class="panel-message" role="alert">
          {{ historyError }}
        </p>
        <HistoryList
          v-if="history?.rows.length"
          ref="historyList"
          :key="history.version"
          :rows="history.rows"
          :selected="commitSelection"
          @select="chooseCommit"
        />
        <p v-else-if="history" class="panel-message empty-panel">
          Aún no hay commits en las referencias de este repositorio.
        </p>
        <div v-if="history?.cursor" class="panel-foot">
          <button
            class="control"
            :aria-disabled="historyBusy"
            @click="readHistory(true)"
          >
            Cargar más commits
          </button>
        </div>
      </section>
      <section
        ref="inspector"
        class="inspector"
        tabindex="-1"
        aria-labelledby="inspector-title"
      >
        <div class="panel-bar">
          <button class="control back-button" @click="back">‹ Volver</button>
          <h2 id="inspector-title">{{ headline }}</h2>
        </div>
        <p v-if="!canInspect" class="panel-message empty-panel">
          {{
            view === "changes"
              ? "Selecciona un archivo para revisar sus cambios."
              : "Selecciona un commit para ver su detalle."
          }}
        </p>
        <div v-if="view === 'history' && canInspect" class="commit-details">
          <p v-if="commitBusy" class="panel-message" role="status">
            Cargando commit…
          </p>
          <p v-if="commitError" class="panel-message" role="alert">
            {{ commitError }}
          </p>
          <button
            v-if="commitError && commitSelection"
            class="control retry"
            @click="readCommit(commitSelection)"
          >
            Reintentar
          </button>
          <template v-if="commit">
            <div class="commit-meta">
              <pre>{{ commit.message }}</pre>
              <div>
                <bdi>{{ commit.author }}</bdi> ·
                <time :datetime="commit.date">{{ commit.date }}</time>
              </div>
              <div class="commit-id">
                <code :title="commit.id">{{ commit.id }}</code><button
                  class="control"
                  @click="copy(commit.id)"
                >
                  Copiar ID
                </button>
              </div>
              <div v-if="commit.parents.length" class="parents">
                <span>{{
                  commit.parents.length === 1
                    ? "Padre"
                    : "Comparar con el padre"
                }}</span>
                <div
                  v-for="parent in commit.parents"
                  :key="parent"
                  class="parent"
                >
                  <button
                    class="control"
                    :aria-pressed="commit.parent === parent"
                    :title="parent"
                    @click="readCommit(commit.id, parent)"
                  >
                    <code>{{ parent.slice(0, 7) }}</code>
                  </button>
                  <button
                    v-if="history?.rows.some(({ id }) => id === parent)"
                    class="control"
                    @click="jumpToParent(parent)"
                  >
                    Ver en el grafo
                  </button>
                </div>
              </div>
            </div>
            <h3 v-if="!commit.shallow" class="commit-files-title">
              Archivos del commit
              <span class="count">{{ commit.files.length }}</span>
            </h3>
            <FileList
              label="Archivos del commit"
              list-id="commit-files"
              :files="commit.files"
              :selected="commitFileId"
              @select="
                commitFileId = $event;
                pathCopied = false;
                copyError = false;
              "
            />
            <p v-if="commit.shallow" class="panel-message">
              El clon es superficial y el padre de este commit no está
              disponible localmente.
            </p>
            <p v-else-if="!commit.files.length" class="panel-message">
              Sin cambios respecto de la base elegida.
            </p>
          </template>
        </div>
        <template v-if="selectedFile">
          <div class="selected-file">
            <div>
              <h3>
                <bdi>{{ selectedFile.path }}</bdi>
              </h3>
              <small v-if="selectedFile.originalPath"
                >Antes <bdi>{{ selectedFile.originalPath }}</bdi></small
              >
            </div>
            <button class="control" @click="copy(selectedFile.path)">
              Copiar ruta
            </button>
          </div>
          <div v-if="view === 'changes' && alternate" class="linked-diff">
            <button
              class="control"
              @click="selectLocal(alternate.side, alternate.file.id)"
            >
              {{
                alternate.side === "index"
                  ? "Ver versión preparada"
                  : "Ver versión pendiente"
              }}
            </button>
          </div>
          <p v-if="diffBusy && !diff" class="panel-message" role="status">
            Cargando diferencias…
          </p>
          <p v-if="diffError" class="panel-message" role="alert">
            {{ diffError }}
          </p>
          <button v-if="diffError" class="control retry" @click="retryDiff">
            Reintentar
          </button>
          <DiffViewer
            v-if="diff"
            :diff="diff"
            :base="comparison[0]"
            :target="comparison[1]"
            :loading="diffBusy"
            @expand="expandDiff"
          />
        </template>
        <p v-if="pathCopied" class="panel-message" role="status">
          Copiado al portapapeles.
        </p>
        <p v-if="copyError" class="panel-message" role="alert">
          No se pudo copiar al portapapeles.
        </p>
      </section>
    </div>
  </main>
</template>

<style scoped>
.inspection {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-height: 0;
}
.repo-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  padding: 12px 20px;
  background: var(--panel);
  border-bottom: 1px solid var(--line);
}
.repo-identity,
.repo-actions,
.repo-context {
  display: flex;
  align-items: center;
  gap: 8px;
}
.repo-identity {
  gap: 10px;
  min-width: 0;
}
.repository-icon {
  display: grid;
  place-items: center;
  flex: none;
  width: 38px;
  height: 38px;
  color: var(--accent);
  background: var(--selection);
  border: 1px solid var(--line);
  border-radius: 9px;
}
.repo-identity h1 {
  font-size: 17px;
  font-weight: 660;
  letter-spacing: -0.02em;
}
.repo-context {
  color: var(--muted);
  gap: 5px;
  flex-wrap: wrap;
  font-size: 12px;
}
.repo-context svg {
  width: 13px;
  height: 13px;
}
.operation {
  color: var(--danger);
  background: var(--diff-removed);
  border-radius: 4px;
  padding-inline: 5px;
}
.repo-actions {
  flex-wrap: wrap;
}
.repo-actions svg {
  width: 15px;
  height: 15px;
}
.workbench {
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(116px, 15%) minmax(245px, 39%) minmax(0, 1fr);
}
.repo-nav {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 5px;
  padding: 12px 8px;
  border-right: 1px solid var(--line);
}
.repo-nav button {
  justify-content: flex-start;
  gap: 7px;
  padding: 7px;
  text-align: left;
}
.repo-nav button svg {
  width: 15px;
  flex: none;
}
.repo-nav button[aria-current] {
  background: var(--selection);
  color: var(--accent);
  font-weight: 620;
}
.repo-nav .count {
  margin-left: auto;
}
.collection,
.inspector {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}
.collection {
  border-right: 1px solid var(--line);
}
.collection-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
.inspector {
  overflow: auto;
}
.panel-bar {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  min-height: 44px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--line);
}
.panel-bar h2 {
  font-size: 13px;
  font-weight: 670;
}
.panel-bar > span,
.panel-foot {
  color: var(--muted);
  font-size: 11px;
}
.panel-foot {
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--line);
  padding: 8px 12px;
}
.file-group {
  margin-bottom: 12px;
}
.file-group h3,
.commit-files-title {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 8px 12px;
  font-size: 12px;
  background: var(--canvas);
  border-bottom: 1px solid var(--line);
}
.count {
  color: var(--muted);
  min-width: 18px;
  padding-inline: 4px;
  text-align: center;
  border-radius: 5px;
  border: 1px solid var(--line);
  font-size: 11px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}
.empty-panel {
  display: grid;
  place-items: center;
  justify-content: center;
  gap: 10px;
  padding-block: 34px;
  text-align: center;
}
.empty-panel svg {
  width: 24px;
  height: 24px;
  color: var(--accent);
}
.open-error {
  background: var(--diff-removed);
}
.selected-file {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  padding: 10px 12px;
  gap: 8px;
  min-width: 0;
}
.selected-file h3 {
  font:
    600 12px/1.45 ui-monospace,
    monospace;
  overflow-wrap: anywhere;
  margin: 0;
}
.selected-file small,
time {
  color: var(--muted);
  overflow-wrap: anywhere;
}
.selected-file button {
  flex: none;
}
.linked-diff {
  padding: 0 12px 8px;
}
.commit-meta {
  display: grid;
  gap: 7px;
  padding: 12px;
  font-size: 12px;
}
.commit-meta pre {
  margin: 0;
  max-height: 9em;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  font-size: 14px;
  font-weight: 580;
}
.commit-id {
  display: flex;
  align-items: center;
  gap: 8px;
}
.commit-id code {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.commit-id button {
  flex: none;
}
.parents,
.parent {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}
.parents button[aria-pressed="true"] {
  color: var(--accent);
  background: var(--selection);
}
.back-button {
  display: none;
}
.retry {
  align-self: flex-start;
  margin: 0 12px 8px;
}
@media (max-width: 780px) {
  .repo-bar {
    padding-inline: 12px;
  }
  .workbench {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
  }
  .repo-nav {
    flex-direction: row;
    border-right: 0;
    border-bottom: 1px solid var(--line);
    padding: 6px 8px;
  }
  .collection {
    border-right: 0;
  }
  .inspector {
    display: none;
  }
  .inspection[data-detail="true"] .collection {
    display: none;
  }
  .inspection[data-detail="true"] .inspector {
    display: flex;
  }
  .back-button {
    display: flex;
  }
}
</style>
