<script setup lang="ts">
const paths = {
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6",
  system: "M4 4h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM12 18v3M8 21h8",
  light:
    "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
  dark: "M20.8 14.3A9 9 0 0 1 9.7 3.2a9 9 0 1 0 11.1 11.1Z",
  help: "M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 0 1 19 0ZM9.2 9a2.9 2.9 0 0 1 5.7.7c0 2.1-2.9 2.3-2.9 4.2M12 17h.01",
  folder:
    "M3 18V6q0-2 2-2h5l2 2h7q2 0 2 2v2M3 18l2.5-7h17l-2.7 8q-.4 1-1.8 1H5q-2 0-2-2Z",
  branch:
    "M6 5v14m0-14a2 2 0 1 0 0-4 2 2 0 0 0 0 4m0 18a2 2 0 1 0 0-4 2 2 0 0 0 0 4m12-14a2 2 0 1 0 0-4 2 2 0 0 0 0 4M6 15c0-5 12-1 12-6",
  collaboration:
    "M14 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM2 21v-2a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v2M17 4.2a4 4 0 0 1 0 7.6m3 3.6a4 4 0 0 1 2 3.6v2",
  tag: "M3 3h9l9 9-9 9-9-9ZM8 8h.01",
  trash: "M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7",
  changes: "M7 3h8l4 4v14H5V5a2 2 0 0 1 2-2Zm7 0v5h5M8 12h8m-8 4h5",
  refresh:
    "M3 11a9 9 0 0 1 15.6-5L21 9m0-6v6h-6M21 13a9 9 0 0 1-15.6 5L3 15m0 6v-6h6",
  close: "M6 6l12 12m0-12L6 18",
  stage: "M12 4v16M4 12h16",
  unstage: "M4 12h16",
  copy: "M8 8h11v13H8zM16 8V4H4v13h4",
  chevronDown: "M6 9l6 6 6-6",
  chevronUp: "M6 15l6-6 6 6",
  chevronLeft: "M15 18l-6-6 6-6",
  chevronRight: "m9 18 6-6-6-6",
  settings: "M4 6h5m4 0h7M4 12h9m4 0h3M4 18h3m4 0h9M9 3v6m8 0v6m-6 0v6",
};
defineProps<{ name: keyof typeof paths }>();
</script>

<template>
  <svg
    aria-hidden="true"
    width="18"
    height="18"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <path :d="paths[name]" />
  </svg>
</template>
