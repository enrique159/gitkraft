<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { selectFolder } from "../../shared/ipc/desktop";
import AppIcon from "../../shared/ui/AppIcon.vue";
import FolderArtwork from "./FolderArtwork.vue";

const folder = ref<string | null>(null);
const selector = ref<HTMLButtonElement>();
const selecting = ref(false);
const failed = ref(false);
const mac = navigator.platform.startsWith("Mac");

function clearSelection() {
  folder.value = null;
  failed.value = false;
  selector.value?.focus();
}

async function select() {
  if (selecting.value) return;
  selecting.value = true;
  failed.value = false;
  try {
    const label = await selectFolder();
    if (label !== null) folder.value = label;
  } catch {
    failed.value = true;
  } finally {
    selecting.value = false;
  }
}

function shortcut(event: KeyboardEvent) {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    event.shiftKey ||
    event.altKey ||
    event.key.toLowerCase() !== "o" ||
    !(mac ? event.metaKey : event.ctrlKey) ||
    document.querySelector("dialog[open]")
  )
    return;
  event.preventDefault();
  if (!event.repeat) void select();
}
onMounted(() => window.addEventListener("keydown", shortcut));
onUnmounted(() => window.removeEventListener("keydown", shortcut));
</script>

<template>
  <main>
    <section class="welcome" aria-labelledby="heading">
      <FolderArtwork />
      <div aria-live="polite">
        <h1 id="heading">
          <bdi v-if="folder">{{ folder }}</bdi><template v-else
            >Bienvenido a GitKraft</template
          >
        </h1>
        <p v-if="folder">
          Carpeta seleccionada. La inspección del repositorio estará disponible
          en una próxima versión.
        </p>
        <p v-else>
          Selecciona la carpeta de tu repositorio local para empezar.
        </p>
      </div>
      <button
        ref="selector"
        class="primary"
        :aria-disabled="selecting"
        :aria-keyshortcuts="mac ? 'Meta+O' : 'Control+O'"
        @click="select"
      >
        <AppIcon name="folder" />
        {{
          selecting
            ? "Seleccionando…"
            : folder
              ? "Cambiar carpeta"
              : "Seleccionar carpeta"
        }}
        <kbd aria-hidden="true">{{ mac ? "⌘ O" : "Ctrl O" }}</kbd>
      </button>
      <button v-if="folder" class="clear" @click="clearSelection">
        Quitar selección
      </button>
      <p v-if="failed" role="alert">
        No se pudo seleccionar la carpeta. Inténtalo de nuevo.
      </p>
    </section>
  </main>
</template>
