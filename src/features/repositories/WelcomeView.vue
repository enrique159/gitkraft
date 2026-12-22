<script setup lang="ts">
import AppIcon from "../../shared/ui/AppIcon.vue";
import FolderArtwork from "./FolderArtwork.vue";
import type { RecentRepository } from "../../shared/ipc/repository";

defineProps<{
  opening: boolean;
  error: string;
  mac: boolean;
  desktop: boolean;
  recents: RecentRepository[];
  recentBusy: boolean;
}>();
defineEmits<{
  open: [];
  initialize: [];
  clone: [];
  openRecent: [id: number];
  removeRecent: [id: number];
  clearRecents: [];
}>();
</script>

<template>
  <main class="welcome-main">
    <section class="welcome" aria-labelledby="heading">
      <FolderArtwork />
      <div>
        <h1 id="heading">Bienvenido a GitKraft</h1>
        <p>
          Abre un repositorio local para revisar su historial y sus cambios.
        </p>
      </div>
      <button
        class="primary"
        :disabled="opening"
        :aria-keyshortcuts="mac ? 'Meta+O' : 'Control+O'"
        @click="$emit('open')"
      >
        <AppIcon name="folder" />
        {{ opening ? "Abriendo…" : "Abrir repositorio" }}
        <kbd aria-hidden="true">{{ mac ? "⌘ O" : "Ctrl O" }}</kbd>
      </button>
      <button
        class="control initialize-action"
        :disabled="opening || !desktop"
        :title="
          desktop ? 'Inicializar una carpeta local' : 'Disponible en escritorio'
        "
        @click="$emit('initialize')"
      >
        Inicializar repositorio
      </button>
      <button
        v-if="desktop"
        class="control initialize-action"
        :disabled="opening"
        @click="$emit('clone')"
      >
        Clonar repositorio
      </button>
      <section
        v-if="recents.length"
        class="recent-panel"
        aria-labelledby="recent-title"
      >
        <div class="recent-heading">
          <h2 id="recent-title">Repositorios recientes</h2>
          <button
            class="control"
            :disabled="recentBusy"
            @click="$emit('clearRecents')"
          >
            Borrar lista
          </button>
        </div>
        <ul class="recent-list">
          <li v-for="item in recents" :key="item.id">
            <button
              class="recent-open"
              :disabled="recentBusy || opening"
              @click="$emit('openRecent', item.id)"
            >
              <AppIcon name="folder" />
              <span
                ><strong>{{ item.name }}</strong
                ><small>{{ item.root }}</small></span
              >
            </button>
            <button
              class="icon-button recent-remove"
              :aria-label="`Quitar ${item.name} de recientes`"
              :disabled="recentBusy"
              @click="$emit('removeRecent', item.id)"
            >
              <AppIcon name="close" />
            </button>
          </li>
        </ul>
      </section>
      <p v-if="error" role="alert">
        {{ error }}
      </p>
    </section>
  </main>
</template>
