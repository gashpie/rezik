<!-- A line icon. It has no name of its own for a screen reader: the button around it has. -->
<script module lang="ts">
  const PATHS = {
    select: "M5 3l14 8-6 2-3 6z",
    rectangle: "M4 6h16v12H4z",
    ellipse: "M12 5c5 0 9 3 9 7s-4 7-9 7-9-3-9-7 4-7 9-7z",
    line: "M5 19L19 5",
    text: "M5 8V5h14v3M12 5v14M9 19h6",
    tabs: "M9 6H4v12h5M15 6h5v12h-5M9 3v6M15 3v6M9 15v6M15 15v6",
    nest: "M3 3h18v18H3zM7 7h7v4h-3v3H7zM17 17h-6",
    undo: "M9 7L4 12l5 5M4 12h11a5 5 0 010 10",
    redo: "M15 7l5 5-5 5M20 12H9a5 5 0 000 10",
    "mirror-h": "M12 3v18M9 7L3 17h6zM15 7l6 10h-6z",
    "mirror-v": "M3 12h18M7 9l10-6v6zM7 15l10 6v-6z",
    "align-left": "M4 3v18M8 7h12M8 16h7",
    "align-centerx": "M12 3v18M5 8h14M8 16h8",
    "align-right": "M20 3v18M4 7h12M9 16h7",
    "align-top": "M3 4h18M7 8v12M16 8v7",
    "align-centery": "M3 12h18M8 5v14M16 8v8",
    "align-bottom": "M3 20h18M7 4v12M16 9v7",
    "distribute-h": "M4 3v18M20 3v18M12 8v8",
    "distribute-v": "M3 4h18M3 20h18M8 12h8",
    up: "M12 19V5M6 11l6-6 6 6",
    down: "M12 5v14M6 13l6 6 6-6",
    left: "M19 12H5M11 6l-6 6 6 6",
    right: "M5 12h14M13 6l6 6-6 6",
    origin: "M12 3v18M3 12h18M12 7a5 5 0 100 10 5 5 0 000-10z",
    settings: "M10.4 4.8L10.7 1.9L13.3 1.9L13.6 4.8A7.4 7.4 0 0116 5.8L18.2 3.9L20.1 5.8L18.2 8A7.4 7.4 0 0119.2 10.4L22.1 10.7L22.1 13.3L19.2 13.6A7.4 7.4 0 0118.2 16L20.1 18.2L18.2 20.1L16 18.2A7.4 7.4 0 0113.6 19.2L13.3 22.1L10.7 22.1L10.4 19.2A7.4 7.4 0 018 18.2L5.8 20.1L3.9 18.2L5.8 16A7.4 7.4 0 014.8 13.6L1.9 13.3L1.9 10.7L4.8 10.4A7.4 7.4 0 015.8 8L3.9 5.8L5.8 3.9L8 5.8A7.4 7.4 0 0110.4 4.8zM12 9a3 3 0 100 6 3 3 0 000-6z",
    sun: "M12 8a4 4 0 100 8 4 4 0 000-8zM12 2v2.5M12 19.5V22M2 12h2.5M19.5 12H22M5 5l1.7 1.7M17.3 17.3L19 19M5 19l1.7-1.7M17.3 6.7L19 5",
    moon: "M20 14.5A8.5 8.5 0 019.5 4 8.5 8.5 0 1020 14.5z",
    check: "M5 12l5 5L19 7",
    plus: "M12 5v14M5 12h14",
    copy: "M8 8h12v12H8zM4 16V4h12",
    grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
    delete: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
    close: "M6 6l12 12M18 6L6 18",
    "to-layer": "M4 12h12M11 7l5 5-5 5M20 5v14",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  const { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg
  aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
  stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"
><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
  }
</style>
