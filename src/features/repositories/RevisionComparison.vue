<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";
import {
  compareRevisions,
  getDiff,
  repositoryError,
  type Comparison,
  type Diff,
} from "../../shared/ipc/repository";
import DiffViewer from "../changes/DiffViewer.vue";
import FileList from "../changes/FileList.vue";

const props = defineProps<{ repoId: string }>();
const dialog = ref<HTMLDialogElement>();
const base = ref("");
const target = ref("");
const result = shallowRef<Comparison>();
const patch = shallowRef<Diff>();
const selected = ref<number | null>(null);
const busy = ref(false);
const diffBusy = ref(false);
const error = ref("");
const diffError = ref("");
const complete = computed(() => base.value.trim() && target.value.trim());
let sequence = 0;
let blocks = 1;

function show(left = "", right = "") {
  base.value = left;
  target.value = right;
  result.value = undefined;
  error.value = "";
  selected.value = null;
  dialog.value?.showModal();
  if (complete.value) void compare();
}

async function compare() {
  if (!complete.value || busy.value) return;
  ++sequence;
  busy.value = true;
  diffBusy.value = false;
  error.value = "";
  diffError.value = "";
  selected.value = null;
  result.value = undefined;
  patch.value = undefined;
  try {
    result.value = await compareRevisions(
      props.repoId,
      base.value.trim(),
      target.value.trim(),
    );
  } catch (reason) {
    error.value = repositoryError(
      reason,
      "No se pudieron comparar las revisiones. Revisa los identificadores completos.",
    );
  } finally {
    busy.value = false;
  }
}

async function readFile(id: number, more = false) {
  const comparison = result.value;
  if (!comparison) return;
  const request = ++sequence;
  blocks = more ? blocks + 1 : 1;
  selected.value = id;
  diffBusy.value = true;
  diffError.value = "";
  if (!more) patch.value = undefined;
  try {
    const next = await getDiff({
      repoId: props.repoId,
      side: "comparison",
      version: comparison.version,
      fileId: id,
      blocks,
    });
    if (request === sequence) patch.value = next;
  } catch (reason) {
    if (request === sequence) diffError.value = repositoryError(reason);
  } finally {
    if (request === sequence) diffBusy.value = false;
  }
}

function reverse() {
  const previous = base.value;
  base.value = target.value;
  target.value = previous;
  void compare();
}

defineExpose({ show });
</script>

<template>
  <dialog ref="dialog" class="revision-dialog" aria-labelledby="revision-title">
    <div class="collaboration-heading">
      <h2 id="revision-title">Comparar revisiones</h2>
      <button class="control" @click="dialog?.close()">Cerrar</button>
    </div>
    <form class="collaboration-grid" @submit.prevent="compare">
      <label class="collaboration-field"
        >Commit base
        <input
          v-model="base"
          placeholder="ID completo"
          spellcheck="false"
          required
          :disabled="busy"
        />
      </label>
      <label class="collaboration-field"
        >Commit destino
        <input
          v-model="target"
          placeholder="ID completo"
          spellcheck="false"
          required
          :disabled="busy"
        />
      </label>
      <div class="collaboration-actions">
        <button class="primary" :disabled="!complete || busy">Comparar</button>
        <button
          type="button"
          class="control"
          :disabled="!complete || busy"
          @click="reverse"
        >
          Invertir base y destino
        </button>
      </div>
    </form>
    <p v-if="busy" role="status">Comparando revisiones…</p>
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-if="result">
      <p v-if="!result.files.length">
        Las revisiones tienen el mismo contenido.
      </p>
      <div v-else class="comparison-body">
        <FileList
          label="Archivos de la comparación"
          list-id="comparison-files"
          :files="result.files"
          :selected="selected"
          @select="readFile($event)"
        />
        <div class="comparison-patch">
          <DiffViewer
            v-if="patch"
            :diff="patch"
            :base="result.base.slice(0, 7)"
            :target="result.target.slice(0, 7)"
            :loading="diffBusy"
            @expand="selected !== null && readFile(selected, true)"
          />
          <p v-else-if="diffBusy" role="status">Cargando diferencias…</p>
          <p v-else-if="!diffError">
            Selecciona un archivo para revisar sus diferencias.
          </p>
          <p v-if="diffError" role="alert">{{ diffError }}</p>
        </div>
      </div>
    </template>
  </dialog>
</template>

<style scoped>
.revision-dialog {
  width: min(66rem, 96vw);
  max-width: none;
}
.comparison-body {
  display: grid;
  grid-template-columns: minmax(11rem, 1fr) minmax(0, 3fr);
  gap: 1rem;
  margin-top: 1rem;
}
.comparison-patch {
  min-width: 0;
  height: min(46vh, 34rem);
  display: flex;
  flex-direction: column;
}
@media (max-width: 720px) {
  .comparison-body {
    grid-template-columns: minmax(0, 1fr);
  }
  .comparison-body :deep(.file-list) {
    max-height: 14rem;
  }
}
</style>
