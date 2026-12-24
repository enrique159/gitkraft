<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  chooseConflictSide,
  getConflict,
  markResolved,
  repositoryError,
  saveResolution,
  type ConflictSide,
  type ConflictView,
  type Status,
} from "../../shared/ipc/repository";

const props = defineProps<{
  active: boolean;
  repoId: string;
  version: string;
  fileId: number;
  operation: string | null;
}>();
const emit = defineEmits<{ updated: [status: Status] }>();
const conflict = ref<ConflictView>();
const result = ref("");
const currentVersion = ref("");
const loading = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const deleteDialog = ref<HTMLDialogElement>();
let sequence = 0;

const sourceLabels = computed(() =>
  props.operation === "rebase"
    ? { ours: "Destino del rebase", theirs: "Commit reaplicado" }
    : { ours: "Rama actual", theirs: "Rama integrada" },
);
const hasDeletionSide = computed(
  () => !!conflict.value && (!conflict.value.ours || !conflict.value.theirs),
);
const markersRemaining = computed(
  () =>
    conflict.value?.kind === "text" &&
    (result.value.includes("<<<<<<<") ||
      result.value.includes("=======") ||
      result.value.includes(">>>>>>>")),
);

async function load(version = props.version) {
  if (!props.active || !version) return;
  const request = ++sequence;
  loading.value = true;
  error.value = "";
  try {
    const next = await getConflict(props.repoId, version, props.fileId);
    if (request !== sequence) return;
    conflict.value = next;
    result.value = next.result;
    currentVersion.value = next.version;
  } catch (reason) {
    if (request === sequence) error.value = repositoryError(reason);
  } finally {
    if (request === sequence) loading.value = false;
  }
}

watch(
  () => [props.active, props.version, props.fileId] as const,
  ([active]) => {
    if (active) void load();
    else ++sequence;
  },
  { immediate: true },
);

async function save() {
  const current = conflict.value;
  if (!current || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "Guardando resultado…";
  try {
    const updated = await saveResolution(
      props.repoId,
      currentVersion.value,
      props.fileId,
      current.resultRevision,
      result.value,
    );
    emit("updated", updated);
    await load(updated.version);
    notice.value =
      "Resultado guardado en disco. El conflicto sigue pendiente en el índice.";
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo guardar el resultado.");
  } finally {
    busy.value = false;
  }
}

async function choose(side: "ours" | "theirs") {
  const current = conflict.value;
  if (!current || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "Copiando versión elegida…";
  try {
    const updated = await chooseConflictSide(
      props.repoId,
      currentVersion.value,
      props.fileId,
      current.resultRevision,
      side,
    );
    emit("updated", updated);
    await load(updated.version);
    notice.value =
      "Versión copiada al archivo. Marca el conflicto como resuelto cuando termines.";
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo elegir esa versión.");
  } finally {
    busy.value = false;
  }
}

async function resolve(deleted = false) {
  const current = conflict.value;
  if (!current || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "Actualizando el índice…";
  try {
    const updated = await markResolved(
      props.repoId,
      currentVersion.value,
      props.fileId,
      current.resultRevision,
      deleted,
    );
    emit("updated", updated);
    conflict.value = undefined;
    notice.value = deleted
      ? "Archivo eliminado y conflicto resuelto."
      : "Conflicto marcado como resuelto.";
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo actualizar el índice.");
  } finally {
    busy.value = false;
  }
}

function chooseDeletion() {
  deleteDialog.value?.showModal();
}

function sideTitle(
  side: "base" | "ours" | "theirs",
  value: ConflictSide | null,
) {
  if (!value)
    return side === "base"
      ? "Base no disponible"
      : "El lado elimina el archivo";
  return side === "base" ? "Base común" : sourceLabels.value[side];
}
</script>

<template>
  <section class="conflict-editor" aria-labelledby="conflict-editor-title">
    <header class="conflict-header">
      <div>
        <h3 id="conflict-editor-title">Resolver conflicto</h3>
        <p>{{ conflict?.path }}</p>
      </div>
      <button class="control" :disabled="loading || busy" @click="load()">
        Actualizar
      </button>
    </header>
    <p v-if="loading" class="panel-message" role="status">
      Cargando versiones…
    </p>
    <p v-if="error" class="panel-message" role="alert">{{ error }}</p>
    <p v-if="notice" class="panel-message" role="status">{{ notice }}</p>
    <template v-if="conflict">
      <p v-if="conflict.kind === 'binary'" class="conflict-warning">
        Este conflicto contiene datos binarios. Elige una versión completa antes
        de marcarlo como resuelto.
      </p>
      <p v-if="markersRemaining" class="conflict-warning" role="status">
        El resultado todavía contiene marcadores de conflicto. Revísalos antes
        de marcarlo como resuelto.
      </p>
      <div class="conflict-sides">
        <section
          v-for="side in ['base', 'ours', 'theirs'] as const"
          :key="side"
          class="conflict-side"
        >
          <header>
            <h4>{{ sideTitle(side, conflict[side]) }}</h4>
            <button
              v-if="side !== 'base' && conflict[side]"
              class="control"
              :disabled="busy || loading"
              @click="choose(side)"
            >
              Usar esta versión
            </button>
          </header>
          <pre v-if="conflict[side] && !conflict[side]!.binary">{{
            conflict[side]!.content
          }}</pre>
          <p v-else-if="conflict[side]" class="conflict-binary">
            Versión binaria · {{ conflict[side]!.objectId.slice(0, 12) }}
          </p>
          <p v-else class="conflict-absent">{{ sideTitle(side, null) }}</p>
        </section>
      </div>
      <label v-if="conflict.kind === 'text'" class="conflict-result">
        Resultado editable
        <textarea
          v-model="result"
          spellcheck="false"
          :disabled="busy"
          rows="14"
        />
      </label>
      <div class="conflict-actions">
        <button
          v-if="conflict.kind === 'text'"
          class="control"
          :disabled="busy || loading || result === conflict.result"
          @click="save"
        >
          {{ busy ? "Guardando…" : "Guardar resultado en disco" }}
        </button>
        <button
          class="primary"
          :disabled="
            busy ||
            loading ||
            (conflict.kind === 'text' && result !== conflict.result)
          "
          @click="resolve(false)"
        >
          Marcar resuelto en el índice
        </button>
        <button
          v-if="hasDeletionSide"
          class="control danger-control"
          :disabled="busy || loading"
          @click="chooseDeletion"
        >
          Eliminar archivo y marcar resuelto…
        </button>
      </div>
      <p class="conflict-help">
        Guardar solo actualiza el archivo. Marcar resuelto cambia el índice y
        permite continuar la operación.
      </p>
    </template>
    <dialog
      ref="deleteDialog"
      class="conflict-delete-dialog"
      aria-labelledby="delete-conflict-title"
    >
      <h3 id="delete-conflict-title">¿Eliminar y marcar resuelto?</h3>
      <p>
        El archivo se quitará del directorio de trabajo y del índice para
        resolver esta ruta.
      </p>
      <div class="conflict-actions">
        <button class="control" autofocus @click="deleteDialog?.close()">
          Cancelar
        </button>
        <button
          class="control danger-control"
          :disabled="busy"
          @click="
            deleteDialog?.close();
            resolve(true);
          "
        >
          Eliminar y resolver
        </button>
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.conflict-editor {
  min-width: 0;
  padding: 14px;
  border-top: 1px solid var(--line);
}
.conflict-header,
.conflict-side header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.conflict-header h3,
.conflict-side h4 {
  margin: 0;
}
.conflict-header p {
  margin: 3px 0 0;
  color: var(--muted);
  overflow-wrap: anywhere;
}
.conflict-sides {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr));
  gap: 8px;
  margin: 12px 0;
}
.conflict-side {
  min-width: 0;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--panel);
}
.conflict-side h4 {
  font-size: 13px;
}
.conflict-side pre,
.conflict-result textarea {
  width: 100%;
  min-height: 90px;
  max-height: 260px;
  overflow: auto;
  margin: 8px 0 0;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 5px;
  color: var(--ink);
  background: var(--canvas);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font:
    12px/1.5 ui-monospace,
    monospace;
}
.conflict-binary,
.conflict-absent {
  color: var(--muted);
  font-size: 12px;
}
.conflict-result {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 12px 0;
  font-size: 13px;
}
.conflict-result textarea {
  resize: vertical;
  max-height: 50vh;
  min-height: 220px;
}
.conflict-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 12px;
}
.conflict-help {
  color: var(--muted);
  font-size: 12px;
}
.conflict-warning {
  padding: 8px;
  border-left: 3px solid var(--danger);
  background: var(--subtle);
}
.danger-control {
  color: var(--danger);
}
.conflict-delete-dialog {
  max-width: min(440px, calc(100vw - 32px));
  color: var(--ink);
  background: var(--panel);
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 18px;
}
.conflict-delete-dialog::backdrop {
  background: #0008;
}
</style>
