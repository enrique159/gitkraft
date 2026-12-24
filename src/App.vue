<script setup lang="ts">
import {
  computed,
  nextTick,
  onMounted,
  onUnmounted,
  ref,
  shallowRef,
} from "vue";
import { version } from "../package.json";
import { checkGit, type GitStatus } from "./shared/ipc/desktop";
import AppIcon from "./shared/ui/AppIcon.vue";
import {
  closeRepository,
  cloneRepository,
  clearRecentRepositories,
  getAppSettings,
  initializeRepository,
  openRecentRepository,
  openRepository,
  repositoryError,
  removeRecentRepository,
  setGlobalIdentity,
  setRememberRepositories,
  setShortcut,
  type AppSettings,
  type Repository,
  type ShortcutAction,
} from "./shared/ipc/repository";
import RepositoryView from "./features/repositories/RepositoryView.vue";
import WelcomeView from "./features/repositories/WelcomeView.vue";

const themes = { system: "Sistema", light: "Claro", dark: "Oscuro" } as const;
const theme = ref<keyof typeof themes>("system");
const help = ref<HTMLDialogElement>();
const helpButton = ref<HTMLButtonElement>();
const initializeDialog = ref<HTMLDialogElement>();
const cloneDialog = ref<HTMLDialogElement>();
const cloneSource = ref("");
const cloneProgress = ref("");
const activeTransfers = ref(new Map<string, string>());
function transfer(id: string, message: string) {
  if (message) activeTransfers.value.set(id, message);
  else activeTransfers.value.delete(id);
}
const settingsDialog = ref<HTMLDialogElement>();
const settingsButton = ref<HTMLButtonElement>();
const branchName = ref("main");
const git = ref<GitStatus>({ state: "checking" });
const repository = shallowRef<Repository>();
const recents = shallowRef<AppSettings>({
  rememberRepositories: true,
  repositories: [],
  identity: { name: null, email: null },
  shortcuts: {
    openRepository: "Mod+O",
    searchHistory: "Mod+F",
    createCommit: "Mod+Enter",
  },
});
const opening = ref(false);
const recentBusy = ref(false);
const identityName = ref("");
const identityEmail = ref("");
const identityBusy = ref(false);
const settingsError = ref("");
const settingsNotice = ref("");
const shortcutBusy = ref(false);
const captureAction = ref<ShortcutAction>();
const error = ref("");
const mac = navigator.platform.startsWith("Mac");
const app = ref<HTMLElement>();

async function open() {
  if (opening.value) return;
  opening.value = true;
  error.value = "";
  try {
    const selected = await openRepository();
    if (selected) {
      repository.value = selected;
      await refreshRecents();
      await nextTick();
      app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
    }
  } catch (reason) {
    error.value = repositoryError(
      reason,
      "No se pudo abrir el repositorio. Inténtalo de nuevo.",
    );
  } finally {
    opening.value = false;
  }
}
async function refreshRecents() {
  try {
    recents.value = await getAppSettings();
  } catch (reason) {
    error.value = repositoryError(
      reason,
      "No se pudo leer la lista de recientes.",
    );
  }
}
async function openRecent(id: number) {
  if (opening.value) return;
  opening.value = true;
  error.value = "";
  try {
    const selected = await openRecentRepository(id);
    if (selected) {
      repository.value = selected;
      await refreshRecents();
      await nextTick();
      app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
    }
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo abrir ese reciente.");
  } finally {
    opening.value = false;
  }
}
async function initialize() {
  if (opening.value) return;
  opening.value = true;
  error.value = "";
  initializeDialog.value?.close();
  try {
    const selected = await initializeRepository(branchName.value);
    if (selected) {
      repository.value = selected;
      await refreshRecents();
      await nextTick();
      app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
    }
  } catch (reason) {
    error.value = repositoryError(
      reason,
      "No se pudo inicializar el repositorio.",
    );
  } finally {
    opening.value = false;
  }
}
async function clone(local = false) {
  if (opening.value || (!local && !cloneSource.value.trim())) return;
  opening.value = true;
  error.value = "";
  cloneDialog.value?.close();
  try {
    const selected = await cloneRepository(
      local ? null : cloneSource.value.trim(),
      (stage) => {
        cloneProgress.value =
          stage === "transferring" ? "Clonando repositorio…" : "Abriendo clon…";
      },
    );
    if (selected) {
      repository.value = selected;
      cloneSource.value = "";
      await refreshRecents();
      await nextTick();
      app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
    }
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo clonar el repositorio.");
  } finally {
    cloneProgress.value = "";
    opening.value = false;
  }
}
async function toggleRemember(value: boolean) {
  if (recentBusy.value) return;
  recentBusy.value = true;
  settingsError.value = "";
  try {
    recents.value = await setRememberRepositories(value, repository.value?.id);
  } catch (reason) {
    settingsError.value = repositoryError(
      reason,
      "No se pudo guardar esta preferencia.",
    );
  } finally {
    recentBusy.value = false;
  }
}
async function removeRecent(id: number) {
  recentBusy.value = true;
  try {
    recents.value = await removeRecentRepository(id);
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo quitar ese reciente.");
  } finally {
    recentBusy.value = false;
  }
}
async function clearRecents() {
  recentBusy.value = true;
  try {
    recents.value = await clearRecentRepositories();
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo borrar la lista.");
  } finally {
    recentBusy.value = false;
  }
}
function showSettings() {
  identityName.value = recents.value.identity.name ?? "";
  identityEmail.value = recents.value.identity.email ?? "";
  settingsError.value = "";
  settingsNotice.value = "";
  settingsDialog.value?.showModal();
}
async function saveGlobalIdentity() {
  if (identityBusy.value) return;
  identityBusy.value = true;
  settingsError.value = "";
  settingsNotice.value = "";
  try {
    recents.value = await setGlobalIdentity(
      identityName.value,
      identityEmail.value,
    );
    settingsNotice.value = "Identidad guardada para los commits de GitKraft.";
  } catch (reason) {
    settingsError.value = repositoryError(
      reason,
      "No se pudo guardar la identidad global.",
    );
  } finally {
    identityBusy.value = false;
  }
}
async function close() {
  if (!repository.value || opening.value) return;
  const id = repository.value.id;
  repository.value = undefined;
  error.value = "";
  await nextTick();
  app.value?.querySelector<HTMLElement>(".primary")?.focus();
  try {
    await closeRepository(id);
  } catch (reason) {
    error.value = repositoryError(reason);
  }
}
async function openWorktree(selected: Repository) {
  repository.value = selected;
  await refreshRecents();
  await nextTick();
  app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
}
function shortcut(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || event.repeat) return;
  if (document.querySelector("dialog[open]")) return;
  const bindings = recents.value.shortcuts;
  const action = (Object.keys(bindings) as ShortcutAction[]).find((key) =>
    shortcutMatches(event, bindings[key]),
  );
  if (!action) return;
  event.preventDefault();
  if (action === "openRepository") void open();
  else
    window.dispatchEvent(
      new CustomEvent("gitkraft:shortcut", { detail: action }),
    );
}
function shortcutMatches(event: KeyboardEvent, binding: string) {
  const parts = binding.split("+");
  const key =
    event.key === " "
      ? "Space"
      : event.key.length === 1
        ? event.key.toUpperCase()
        : event.key;
  return (
    (mac ? event.metaKey : event.ctrlKey) &&
    event.shiftKey === parts.includes("Shift") &&
    event.altKey === parts.includes("Alt") &&
    key === parts.at(-1)
  );
}
function displayShortcut(binding: string) {
  return binding
    .split("+")
    .map((part) => {
      if (part === "Mod") return mac ? "⌘" : "Ctrl";
      if (part === "Shift") return mac ? "⇧" : "Shift";
      if (part === "Alt") return mac ? "⌥" : "Alt";
      if (part === "Enter") return mac ? "↵" : "Enter";
      if (part === "Space") return "Espacio";
      return part;
    })
    .join(" + ");
}
function beginShortcutCapture(action: ShortcutAction) {
  captureAction.value = action;
  settingsError.value =
    "Pulsa Mod (⌘ o Ctrl) y una tecla para asignar el atajo.";
  settingsNotice.value = "";
}
async function captureShortcut(event: KeyboardEvent) {
  const action = captureAction.value;
  if (!action) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    captureAction.value = undefined;
    settingsError.value = "";
    return;
  }
  if (["Meta", "Control", "Shift", "Alt"].includes(event.key)) return;
  const key =
    event.key === " "
      ? "Space"
      : event.key.length === 1
        ? event.key.toUpperCase()
        : event.key;
  if (
    !(mac ? event.metaKey : event.ctrlKey) ||
    !(/^[A-Z0-9]$/.test(key) || key === "Enter" || key === "Space")
  ) {
    settingsError.value =
      "Usa ⌘/Ctrl, opcionalmente Shift o Alt, y una letra, número, Espacio o Intro.";
    return;
  }
  const binding = [
    "Mod",
    ...(event.shiftKey ? ["Shift"] : []),
    ...(event.altKey ? ["Alt"] : []),
    key,
  ].join("+");
  if (
    Object.entries(recents.value.shortcuts).some(
      ([other, assigned]) => other !== action && assigned === binding,
    )
  ) {
    settingsError.value = "Esa combinación ya está asignada a otra acción.";
    return;
  }
  shortcutBusy.value = true;
  settingsError.value = "";
  try {
    recents.value = await setShortcut(action, binding);
    settingsNotice.value = "Atajo guardado.";
    captureAction.value = undefined;
  } catch (reason) {
    settingsError.value = repositoryError(
      reason,
      "No se pudo guardar el atajo. Comprueba que no esté asignado a otra acción.",
    );
  } finally {
    shortcutBusy.value = false;
  }
}
onMounted(() => window.addEventListener("keydown", shortcut));
onUnmounted(() => window.removeEventListener("keydown", shortcut));
const messages = {
  GIT_UNAVAILABLE:
    "No se encontró Git. Comprueba la instalación y vuelve a intentarlo.",
  GIT_TIMEOUT: "Git tardó demasiado en responder. Vuelve a intentarlo.",
  GIT_FAILED: "No se pudo comprobar la versión de Git. Revisa la instalación.",
};
const status = computed(() => {
  const result = git.value;
  switch (result.state) {
    case "checking":
      return "Comprobando Git…";
    case "ready":
      return "Git " + result.version;
    case "preview":
      return "Vista web · Selección simulada";
    case "error":
      return messages[result.code];
  }
});

async function refresh() {
  git.value = { state: "checking" };
  git.value = await checkGit();
}
onMounted(refresh);
onMounted(refreshRecents);
</script>

<template>
  <div ref="app" class="app" :data-theme="theme" :data-workspace="!!repository">
    <header>
      <div class="brand">
        <img src="./mark.svg" alt="" width="30" height="30" />GitKraft
      </div>
      <div class="themes" role="group" aria-label="Apariencia">
        <button
          v-for="(label, key) in themes"
          :key="key"
          :aria-pressed="theme === key"
          :title="label"
          :aria-label="label"
          @click="theme = key"
        >
          <AppIcon :name="key" />
        </button>
      </div>
      <button
        ref="settingsButton"
        class="icon-button"
        aria-label="Configuración"
        title="Configuración"
        @click="showSettings"
      >
        <AppIcon name="settings" />
      </button>
      <button
        ref="helpButton"
        class="icon-button"
        aria-label="Ayuda"
        title="Ayuda"
        @click="help?.showModal()"
      >
        <AppIcon name="help" />
      </button>
    </header>
    <RepositoryView
      v-if="repository"
      :key="repository.id"
      :repository="repository"
      :opening="opening"
      :error="error"
      :desktop="git.state !== 'preview'"
      :identity-configured="!!recents.identity.name && !!recents.identity.email"
      :shortcuts="recents.shortcuts"
      @open="open"
      @close="close"
      @worktree-opened="openWorktree"
      :report-progress="transfer"
    />
    <WelcomeView
      v-else
      :opening="opening"
      :error="error"
      :mac="mac"
      :desktop="git.state !== 'preview'"
      :recents="recents.repositories"
      :recent-busy="recentBusy"
      @open="open"
      @initialize="initializeDialog?.showModal()"
      @clone="cloneDialog?.showModal()"
      @open-recent="openRecent"
      @remove-recent="removeRecent"
      @clear-recents="clearRecents"
    />
    <footer>
      <span v-if="cloneProgress || activeTransfers.size" role="status">
        {{ cloneProgress || [...activeTransfers.values()].join(" · ") }}
      </span>
      <span class="status" role="status" :data-state="git.state">{{
        status
      }}</span>
      <button
        v-if="git.state !== 'preview'"
        class="icon-button"
        :disabled="git.state === 'checking'"
        aria-label="Volver a comprobar Git"
        title="Volver a comprobar Git"
        @click="refresh"
      >
        <AppIcon name="refresh" />
      </button>
      <span class="version">v{{ version }}</span>
    </footer>
    <dialog
      ref="help"
      aria-labelledby="help-title"
      @close="helpButton?.focus()"
    >
      <form method="dialog">
        <button class="icon-button" aria-label="Cerrar ayuda" autofocus>
          <AppIcon name="close" />
        </button>
        <h2 id="help-title">Primeros pasos</h2>
        <p>
          GitKraft comprueba si Git está instalado al iniciar. Usa la flecha
          circular de la barra inferior para repetir la comprobación.
        </p>
        <p>
          Abre un repositorio de confianza para consultar cambios locales e
          historial. Usa Actualizar para volver a leer los datos.
        </p>
        <p v-if="git.state === 'preview'">
          La vista web usa una carpeta de ejemplo. Ejecuta GitKraft en el
          escritorio para usar el selector del sistema.
        </p>
      </form>
    </dialog>
    <dialog ref="cloneDialog" aria-labelledby="clone-title">
      <div class="collaboration-heading">
        <h2 id="clone-title">Clonar repositorio</h2>
        <button class="control" @click="cloneDialog?.close()">Cerrar</button>
      </div>
      <form class="collaboration-grid" @submit.prevent="clone()">
        <label class="collaboration-field"
          >URL HTTPS o SSH
          <input v-model="cloneSource" spellcheck="false" autocomplete="off" />
        </label>
        <div class="collaboration-actions">
          <button class="primary" :disabled="!cloneSource.trim()">
            Elegir carpeta de destino
          </button>
          <button class="control" type="button" @click="clone(true)">
            Elegir remoto local
          </button>
        </div>
      </form>
    </dialog>
    <dialog ref="initializeDialog" aria-labelledby="initialize-title">
      <form @submit.prevent="initialize">
        <button
          type="button"
          class="icon-button"
          aria-label="Cerrar inicialización"
          @click="initializeDialog?.close()"
        >
          <AppIcon name="close" />
        </button>
        <h2 id="initialize-title">Inicializar repositorio</h2>
        <p>
          Elige la carpeta en el siguiente paso. Los archivos existentes se
          conservarán.
        </p>
        <label class="dialog-field">
          Rama inicial
          <input v-model="branchName" required maxlength="255" />
        </label>
        <button class="primary" type="submit" :disabled="opening">
          Elegir carpeta
        </button>
      </form>
    </dialog>
    <dialog
      ref="settingsDialog"
      class="settings-dialog"
      aria-labelledby="settings-title"
      @keydown.capture="captureShortcut"
      @close="
        captureAction = undefined;
        settingsButton?.focus();
      "
    >
      <form @submit.prevent="saveGlobalIdentity">
        <button
          type="button"
          class="icon-button settings-close"
          aria-label="Cerrar configuración"
          @click="settingsDialog?.close()"
        >
          <AppIcon name="close" />
        </button>
        <h2 id="settings-title">Configuración</h2>
        <section class="settings-group" aria-labelledby="settings-identity">
          <h3 id="settings-identity">Identidad para commits</h3>
          <p>
            GitKraft usará esta identidad en tus repositorios. Se guarda en la
            configuración de la aplicación y no modifica la configuración global
            de Git.
          </p>
          <label class="dialog-field">
            Nombre
            <input
              v-model="identityName"
              autocomplete="name"
              maxlength="256"
              required
              :disabled="identityBusy || git.state === 'preview'"
            />
          </label>
          <label class="dialog-field">
            Correo
            <input
              v-model="identityEmail"
              type="email"
              autocomplete="email"
              maxlength="320"
              required
              :disabled="identityBusy || git.state === 'preview'"
            />
          </label>
          <button
            class="control settings-save"
            type="submit"
            :disabled="
              identityBusy ||
              git.state === 'preview' ||
              !identityName.trim() ||
              !identityEmail.trim()
            "
          >
            {{ identityBusy ? "Guardando…" : "Guardar identidad" }}
          </button>
        </section>
        <section class="settings-group" aria-labelledby="settings-recents">
          <h3 id="settings-recents">Repositorios recientes</h3>
          <label class="settings-check">
            <input
              type="checkbox"
              :checked="recents.rememberRepositories"
              :disabled="recentBusy || git.state === 'preview'"
              @change="
                toggleRemember(($event.target as HTMLInputElement).checked)
              "
            />
            Recordar repositorios recientes en este dispositivo
          </label>
          <p>Al desactivarlo, se borran las ubicaciones guardadas.</p>
        </section>
        <section class="settings-group" aria-labelledby="settings-shortcuts">
          <h3 id="settings-shortcuts">Atajos de teclado</h3>
          <p>
            Los cambios se guardan en este dispositivo. Mod equivale a ⌘ en Mac
            y Ctrl en otras plataformas.
          </p>
          <div class="shortcut-setting">
            <span>Abrir repositorio</span>
            <button
              class="control"
              type="button"
              :disabled="shortcutBusy || git.state === 'preview'"
              :aria-label="`Cambiar atajo para abrir repositorio, actual ${displayShortcut(recents.shortcuts.openRepository)}`"
              @click="beginShortcutCapture('openRepository')"
            >
              {{
                captureAction === "openRepository"
                  ? "Pulsa combinación…"
                  : displayShortcut(recents.shortcuts.openRepository)
              }}
            </button>
          </div>
          <div class="shortcut-setting">
            <span>Buscar en historial</span>
            <button
              class="control"
              type="button"
              :disabled="shortcutBusy || git.state === 'preview'"
              :aria-label="`Cambiar atajo para buscar en historial, actual ${displayShortcut(recents.shortcuts.searchHistory)}`"
              @click="beginShortcutCapture('searchHistory')"
            >
              {{
                captureAction === "searchHistory"
                  ? "Pulsa combinación…"
                  : displayShortcut(recents.shortcuts.searchHistory)
              }}
            </button>
          </div>
          <div class="shortcut-setting">
            <span>Confirmar índice</span>
            <button
              class="control"
              type="button"
              :disabled="shortcutBusy || git.state === 'preview'"
              :aria-label="`Cambiar atajo para confirmar el índice, actual ${displayShortcut(recents.shortcuts.createCommit)}`"
              @click="beginShortcutCapture('createCommit')"
            >
              {{
                captureAction === "createCommit"
                  ? "Pulsa combinación…"
                  : displayShortcut(recents.shortcuts.createCommit)
              }}
            </button>
          </div>
        </section>
        <p v-if="settingsError" class="settings-message" role="alert">
          {{ settingsError }}
        </p>
        <p v-if="settingsNotice" class="settings-message" role="status">
          {{ settingsNotice }}
        </p>
        <p v-if="git.state === 'preview'" class="settings-message">
          La configuración de identidad y recientes está disponible en la
          aplicación de escritorio.
        </p>
      </form>
    </dialog>
  </div>
</template>
