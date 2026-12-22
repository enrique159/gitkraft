<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";
import {
  getCollaboration,
  previewExchange,
  repositoryError,
  updateCollaboration,
  type Collaboration,
  type CollaborationAction,
  type ExchangePreview,
} from "../../shared/ipc/repository";

const props = defineProps<{
  repoId: string;
  repoName: string;
  reportProgress: (id: string, message: string) => void;
}>();
const emit = defineEmits<{
  refreshed: [];
  compare: [base: string, target: string];
}>();
const dialog = ref<HTMLDialogElement>();
const review = ref<HTMLDialogElement>();
const current = shallowRef<Collaboration>();
const area = ref<"branches" | "tags" | "remotes">("branches");
const busy = ref(false);
const error = ref("");
const notice = ref("");
const branchName = ref("");
const newBranch = ref("");
const start = ref("");
const upstream = ref("");
const tagName = ref("");
const newTag = ref("");
const tagMessage = ref("");
const remoteName = ref("");
const newRemote = ref("");
const url = ref("");
const pushBranch = ref("");
const pushDestination = ref("");
const exchange = shallowRef<ExchangePreview>();
const pending = shallowRef<{
  action?: CollaborationAction;
  description: string;
  version: string;
}>();

const headPrefix = "refs/heads/";
const tagPrefix = "refs/tags/";
const remotePrefix = "refs/remotes/";
const branches = computed(
  () => current.value?.refs.filter((r) => r.name.startsWith(headPrefix)) ?? [],
);
const remoteBranches = computed(
  () =>
    current.value?.refs.filter(
      (r) => r.name.startsWith(remotePrefix) && !r.symbolic,
    ) ?? [],
);
const tags = computed(
  () =>
    current.value?.refs.filter(
      (r) => r.name.startsWith(tagPrefix) && !r.symbolic,
    ) ?? [],
);
const remotes = computed(() => current.value?.remotes ?? []);
const selectedBranch = computed(() =>
  branches.value.find((r) => r.name === branchName.value),
);
const selectedRemote = computed(() =>
  remotes.value.find((r) => r.name === remoteName.value),
);
const activeUpstream = computed(() => {
  const local = branches.value.find((r) => r.name === current.value?.branch);
  return remoteBranches.value.find((r) => r.name === local?.upstream);
});
const short = (name: string) =>
  name.replace(/^refs\/(heads|tags|remotes)\//, "");
const timestamp = (value: number) =>
  new Date(value * 1000).toLocaleString("es");

function selectBranch() {
  upstream.value = selectedBranch.value?.upstream ?? "";
}
function selectRemote() {
  url.value = selectedRemote.value?.fetchUrl ?? "";
}
function selectPushBranch() {
  pushDestination.value = short(pushBranch.value);
}

function useInventory(value: Collaboration) {
  current.value = value;
  branchName.value =
    selectedBranch.value?.name ?? value.branch ?? branches.value[0]?.name ?? "";
  tagName.value =
    tags.value.find((r) => r.name === tagName.value)?.name ??
    tags.value[0]?.name ??
    "";
  remoteName.value = selectedRemote.value?.name ?? remotes.value[0]?.name ?? "";
  pushBranch.value =
    branches.value.find((r) => r.name === pushBranch.value)?.name ??
    branchName.value;
  start.value = value.head ?? branches.value[0]?.target ?? "";
  selectBranch();
  selectRemote();
  selectPushBranch();
}

async function show(tab: typeof area.value = "branches") {
  area.value = tab;
  if (!dialog.value?.open) dialog.value?.showModal();
  if (busy.value) return;
  error.value = "";
  notice.value = "";
  busy.value = true;
  try {
    useInventory(await getCollaboration(props.repoId));
  } catch (reason) {
    error.value = repositoryError(reason);
  } finally {
    busy.value = false;
  }
}

function plan(action: CollaborationAction, description: string) {
  if (!current.value || busy.value) return;
  exchange.value = undefined;
  pending.value = { action, description, version: current.value.version };
  review.value?.showModal();
}

async function apply(
  action: CollaborationAction,
  version = current.value?.version,
) {
  if (!version || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    const updated = await updateCollaboration(
      props.repoId,
      version,
      action,
      (stage) => {
        const message =
          stage === "transferring"
            ? `Transfiriendo datos de ${props.repoName}…`
            : `Actualizando ${props.repoName}…`;
        notice.value = message;
        props.reportProgress(props.repoId, message);
      },
    );
    if (action.kind === "renameBranch") branchName.value = action.destination;
    if (action.kind === "createBranch") branchName.value = action.name;
    if (action.kind === "createTag") tagName.value = action.name;
    if (action.kind === "addRemote") remoteName.value = action.name;
    useInventory(updated);
    notice.value = "Operación completada.";
  } catch (reason) {
    notice.value = "";
    error.value = repositoryError(reason, "No se pudo completar la operación.");
    try {
      useInventory(await getCollaboration(props.repoId));
    } catch {
      current.value = undefined;
    }
  } finally {
    props.reportProgress(props.repoId, "");
    busy.value = false;
    emit("refreshed");
  }
}

function confirm() {
  const item = pending.value;
  if (!item?.action) return;
  review.value?.close();
  void apply(item.action, item.version);
}

function compareUpstream() {
  if (!current.value?.head || !activeUpstream.value?.target) return;
  dialog.value?.close();
  emit("compare", activeUpstream.value.target, current.value.head);
}

async function inspectExchange(
  name: string,
  source: string,
  destination: string,
  description: string,
  action?: CollaborationAction,
) {
  if (!current.value || busy.value) return;
  const version = current.value.version;
  busy.value = true;
  error.value = "";
  try {
    exchange.value = await previewExchange(
      props.repoId,
      version,
      name,
      source,
      destination,
      action?.kind === "push",
    );
    pending.value = { action, description, version };
    review.value?.showModal();
  } catch (reason) {
    error.value = repositoryError(reason);
  } finally {
    busy.value = false;
  }
}

async function publish(source: string, destination: string) {
  const remote = selectedRemote.value;
  if (!remote?.pushUrl || !source || !destination) return;
  const ref = current.value?.refs.find((item) => item.name === source);
  if (!ref) return;
  const action = {
    kind: "push",
    name: remote.name,
    source,
    destination,
  } as const;
  const description = `Publicar ${short(source)} (${(ref.target ?? ref.id).slice(0, 12)}) en ${remote.name} · ${remote.pushUrl} → ${short(destination)}.`;
  if (source.startsWith(headPrefix)) {
    await inspectExchange(
      remote.name,
      source,
      destination,
      description,
      action,
    );
  } else {
    plan(action, description);
  }
}

function inspectDivergence() {
  const tracking = activeUpstream.value?.name;
  const branch = current.value?.branch;
  if (!tracking || !branch) return;
  const remainder = tracking.slice(remotePrefix.length);
  const name = remotes.value.find((item) =>
    remainder.startsWith(item.name + "/"),
  )?.name;
  if (!name) return;
  const destination = headPrefix + remainder.slice(name.length + 1);
  void inspectExchange(
    name,
    branch,
    destination,
    `Comparar los commits de ${short(branch)} y ${short(tracking)}.`,
  );
}

function saveRemote(editing: boolean) {
  const name = editing ? remoteName.value : newRemote.value.trim();
  if (!name || !url.value.trim()) return;
  const destination = url.value.trim();
  plan(
    { kind: editing ? "editRemote" : "addRemote", name, url: destination },
    `${editing ? "Actualizar" : "Añadir"} ${name} con la URL indicada.`,
  );
}

defineExpose({ show });
</script>

<template>
  <dialog
    ref="dialog"
    class="collaboration-dialog"
    aria-labelledby="collaboration-title"
  >
    <div class="collaboration-heading">
      <h2 id="collaboration-title">Colaboración</h2>
      <button class="control" @click="dialog?.close()">Cerrar</button>
    </div>
    <nav class="collaboration-actions" aria-label="Opciones de colaboración">
      <button
        class="control"
        :aria-pressed="area === 'branches'"
        @click="area = 'branches'"
      >
        Ramas
      </button>
      <button
        class="control"
        :aria-pressed="area === 'tags'"
        @click="area = 'tags'"
      >
        Etiquetas
      </button>
      <button
        class="control"
        :aria-pressed="area === 'remotes'"
        @click="area = 'remotes'"
      >
        Remotos y sincronización
      </button>
    </nav>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="notice || busy" role="status">
      {{ notice || "Consultando Git…" }}
    </p>
    <button v-if="!current && !busy" class="control" @click="show(area)">
      Reintentar
    </button>
    <fieldset v-if="current && area === 'branches'" :disabled="busy">
      <legend>Ramas locales</legend>
      <label class="collaboration-field"
        >Rama
        <select v-model="branchName" @change="selectBranch">
          <option value="" disabled>Selecciona una rama</option>
          <option v-for="item in branches" :key="item.name" :value="item.name">
            {{ short(item.name)
            }}{{ item.name === current.branch ? " (actual)" : "" }}
          </option>
        </select>
      </label>
      <div class="collaboration-actions">
        <button
          class="control"
          :disabled="!selectedBranch || branchName === current.branch"
          @click="
            plan(
              { kind: 'switchBranch', name: branchName },
              `Cambiar de ${current.branch ? short(current.branch) : 'HEAD separado'} a ${short(branchName)}. Git rechazará el cambio si hay archivos locales que se sobrescribirían.`,
            )
          "
        >
          Cambiar a esta rama
        </button>
        <button
          class="control"
          :disabled="!selectedBranch || branchName === current.branch"
          @click="
            plan(
              { kind: 'deleteBranch', name: branchName },
              `Eliminar la rama local ${short(branchName)}. Git comprobará que esté integrada y que no se use en otra copia.`,
            )
          "
        >
          Eliminar rama
        </button>
      </div>
      <label class="collaboration-field"
        >Nombre de rama
        <input v-model="newBranch" spellcheck="false" placeholder="mi-rama" />
      </label>
      <label v-if="current.refs.length" class="collaboration-field"
        >Crear desde
        <select v-model="start">
          <option v-if="current.head" :value="current.head">
            HEAD · {{ current.head.slice(0, 7) }}
          </option>
          <template v-for="item in current.refs" :key="item.name">
            <option v-if="item.target && !item.symbolic" :value="item.target">
              {{ short(item.name) }} · {{ item.target.slice(0, 7) }}
            </option>
          </template>
        </select>
      </label>
      <div class="collaboration-actions">
        <button
          class="control"
          :disabled="!newBranch.trim() || !start"
          @click="
            apply({
              kind: 'createBranch',
              name: headPrefix + newBranch.trim(),
              start,
            })
          "
        >
          Crear rama
        </button>
        <button
          class="control"
          :disabled="!selectedBranch || !newBranch.trim()"
          @click="
            plan(
              {
                kind: 'renameBranch',
                name: branchName,
                destination: headPrefix + newBranch.trim(),
              },
              `Renombrar ${short(branchName)} a ${newBranch.trim()}.`,
            )
          "
        >
          Renombrar rama seleccionada
        </button>
      </div>
      <label class="collaboration-field"
        >Rama remota de seguimiento
        <select v-model="upstream" :disabled="!selectedBranch">
          <option value="">Sin seguimiento</option>
          <option
            v-if="
              upstream && !remoteBranches.some((item) => item.name === upstream)
            "
            :value="upstream"
          >
            {{ short(upstream) }} (no disponible)
          </option>
          <option
            v-for="item in remoteBranches"
            :key="item.name"
            :value="item.name"
          >
            {{ short(item.name) }}
          </option>
        </select>
      </label>
      <button
        class="control"
        :disabled="
          !selectedBranch || (selectedBranch.upstream ?? '') === upstream
        "
        @click="
          apply({
            kind: 'setUpstream',
            name: branchName,
            upstream: upstream || null,
          })
        "
      >
        Guardar seguimiento
      </button>
    </fieldset>
    <fieldset v-else-if="current && area === 'tags'" :disabled="busy">
      <legend>Etiquetas locales</legend>
      <label class="collaboration-field"
        >Etiqueta
        <select v-model="tagName">
          <option value="" disabled>Selecciona una etiqueta</option>
          <option v-for="item in tags" :key="item.name" :value="item.name">
            {{ short(item.name) }}
          </option>
        </select>
      </label>
      <button
        class="control"
        :disabled="!tagName"
        @click="
          plan(
            { kind: 'deleteTag', name: tagName },
            `Eliminar la etiqueta local ${short(tagName)}.`,
          )
        "
      >
        Eliminar etiqueta local
      </button>
      <label class="collaboration-field"
        >Nueva etiqueta
        <input v-model="newTag" spellcheck="false" placeholder="v1.0.0" />
      </label>
      <label v-if="current.refs.length" class="collaboration-field"
        >Commit
        <select v-model="start">
          <option v-if="current.head" :value="current.head">
            HEAD · {{ current.head.slice(0, 7) }}
          </option>
          <template v-for="item in current.refs" :key="item.name">
            <option v-if="item.target && !item.symbolic" :value="item.target">
              {{ short(item.name) }} · {{ item.target.slice(0, 7) }}
            </option>
          </template>
        </select>
      </label>
      <label class="collaboration-field"
        >Mensaje para etiqueta anotada
        <textarea v-model="tagMessage" rows="2" />
      </label>
      <button
        class="control"
        :disabled="!newTag.trim() || !start"
        @click="
          apply({
            kind: 'createTag',
            name: tagPrefix + newTag.trim(),
            start,
            message: tagMessage.trim() || null,
          })
        "
      >
        Crear etiqueta
      </button>
      <label class="collaboration-field"
        >Remoto de publicación
        <select v-model="remoteName" @change="selectRemote">
          <option value="" disabled>Selecciona un remoto</option>
          <option v-for="item in remotes" :key="item.name" :value="item.name">
            {{ item.name }}
          </option>
        </select>
      </label>
      <button
        class="control"
        :disabled="!tagName || !selectedRemote?.pushUrl"
        @click="publish(tagName, tagName)"
      >
        Publicar etiqueta
      </button>
    </fieldset>
    <template v-else-if="current">
      <fieldset :disabled="busy">
        <legend>Configuración de remotos</legend>
        <label class="collaboration-field"
          >Remoto
          <select v-model="remoteName" @change="selectRemote">
            <option value="" disabled>Selecciona un remoto</option>
            <option v-for="item in remotes" :key="item.name" :value="item.name">
              {{ item.name }}
            </option>
          </select>
        </label>
        <p v-if="selectedRemote">
          Publicación
          <bdi>{{ selectedRemote.pushUrl ?? "Sin un destino admitido" }}</bdi>
        </p>
        <label class="collaboration-field"
          >URL o ruta local absoluta
          <input v-model="url" spellcheck="false" autocomplete="off" />
        </label>
        <div class="collaboration-actions">
          <button
            class="control"
            :disabled="!remoteName || !url.trim()"
            @click="saveRemote(true)"
          >
            Actualizar URL
          </button>
          <button
            class="control"
            :disabled="!remoteName"
            @click="
              plan(
                { kind: 'removeRemote', name: remoteName },
                `Quitar ${remoteName} y sus referencias locales de seguimiento.`,
              )
            "
          >
            Quitar remoto
          </button>
        </div>
        <label class="collaboration-field"
          >Nombre del nuevo remoto
          <input v-model="newRemote" placeholder="origin" spellcheck="false"
        /></label>
        <button
          class="control"
          :disabled="!newRemote.trim() || !url.trim()"
          @click="saveRemote(false)"
        >
          Añadir con esta URL
        </button>
      </fieldset>
      <fieldset :disabled="busy">
        <legend>Sincronización</legend>
        <p v-if="selectedRemote?.lastFetch">
          Última obtención · {{ timestamp(selectedRemote.lastFetch) }}
        </p>
        <p v-if="current.ahead !== null && current.behind !== null">
          Según la última información local · {{ current.ahead }} por publicar ·
          {{ current.behind }} por integrar.
        </p>
        <div class="collaboration-actions">
          <button
            class="control"
            :disabled="!selectedRemote?.fetchUrl"
            @click="apply({ kind: 'fetch', name: remoteName })"
          >
            Obtener de {{ remoteName || "un remoto" }}
          </button>
          <button
            class="control"
            :disabled="!activeUpstream || !current.behind || !!current.ahead"
            @click="
              plan(
                { kind: 'integrate' },
                `Avanzar ${short(current.branch ?? '')} hasta ${short(activeUpstream?.name ?? '')} por avance directo.`,
              )
            "
          >
            Integrar por avance directo
          </button>
          <button
            class="control"
            :disabled="!activeUpstream || !current.head"
            @click="compareUpstream"
          >
            Comparar con seguimiento
          </button>
          <button
            class="control"
            :disabled="!activeUpstream || !current.head"
            @click="inspectDivergence"
          >
            Ver commits de ambos lados
          </button>
        </div>
        <p v-if="current.ahead && current.behind">
          Las ramas divergieron. Revisa las diferencias entre sus puntas.
        </p>
        <label class="collaboration-field"
          >Rama a publicar
          <select v-model="pushBranch" @change="selectPushBranch">
            <option
              v-for="item in branches"
              :key="item.name"
              :value="item.name"
            >
              {{ short(item.name) }}
            </option>
          </select>
        </label>
        <label class="collaboration-field"
          >Nombre de la rama de destino
          <input v-model="pushDestination" spellcheck="false" />
        </label>
        <button
          class="primary"
          :disabled="
            !selectedRemote?.pushUrl || !pushBranch || !pushDestination.trim()
          "
          @click="publish(pushBranch, headPrefix + pushDestination.trim())"
        >
          Publicar rama
        </button>
      </fieldset>
    </template>
  </dialog>
  <dialog
    ref="review"
    class="collaboration-review"
    aria-labelledby="collaboration-review-title"
  >
    <h2 id="collaboration-review-title">Revisar operación</h2>
    <p>{{ pending?.description }}</p>
    <div v-if="exchange">
      <p v-if="!exchange.remoteKnown">
        Sin una referencia local del destino. Obtén los cambios del remoto para
        confirmar qué commits faltan.
      </p>
      <h3>
        {{
          exchange.remoteKnown
            ? "Commits salientes conocidos"
            : "Commits locales recientes"
        }}
      </h3>
      <ul v-if="exchange.outgoing.length">
        <li v-for="item in exchange.outgoing" :key="item.id">
          <code>{{ item.id.slice(0, 7) }}</code> <bdi>{{ item.subject }}</bdi>
        </li>
      </ul>
      <p v-else>Sin commits salientes.</p>
      <template v-if="exchange.remoteKnown">
        <h3>Commits entrantes conocidos</h3>
        <ul v-if="exchange.incoming.length">
          <li v-for="item in exchange.incoming" :key="item.id">
            <code>{{ item.id.slice(0, 7) }}</code> <bdi>{{ item.subject }}</bdi>
          </li>
        </ul>
        <p v-else>Sin commits entrantes.</p>
      </template>
      <p v-if="exchange.truncated">Se muestran hasta 20 commits por lado.</p>
    </div>
    <div class="collaboration-actions">
      <button class="control" autofocus @click="review?.close()">
        {{ pending?.action ? "Cancelar" : "Cerrar" }}
      </button>
      <button v-if="pending?.action" class="primary" @click="confirm">
        Confirmar
      </button>
    </div>
  </dialog>
</template>

<style scoped>
.collaboration-dialog {
  width: min(40rem, 94vw);
  max-width: none;
  overflow-wrap: anywhere;
}
fieldset {
  display: grid;
  gap: 0.65rem;
  min-width: 0;
  border: 1px solid var(--line);
  margin: 1rem 0 0;
  padding: 0.75rem;
  border-radius: 0.65rem;
}
fieldset > button {
  justify-self: start;
}
fieldset p {
  margin: 0;
}
.collaboration-review {
  overflow-wrap: anywhere;
}
</style>
