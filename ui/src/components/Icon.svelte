<!-- A line icon. It has no name of its own for a screen reader: the button around it has. -->
<script module lang="ts">
  const PATHS = {
    select: "M5 3l14 8-6 2-3 6z",
    rectangle: "M4 6h16v12H4z",
    ellipse: "M12 5c5 0 9 3 9 7s-4 7-9 7-9-3-9-7 4-7 9-7z",
    line: "M5 19L19 5",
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
    settings: "M12 9a3 3 0 100 6 3 3 0 000-6zM12 2v4M12 18v4M2 12h4M18 12h4M5 5l3 3M16 16l3 3M5 19l3-3M16 8l3-3",
    check: "M5 12l5 5L19 7",
    plus: "M12 5v14M5 12h14",
    copy: "M8 8h12v12H8zM4 16V4h12",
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
