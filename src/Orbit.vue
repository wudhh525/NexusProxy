<script setup lang="ts">
const waves = Array.from({ length: 42 }, (_, i) => {
  const t = i / 41;
  return (
    "M 0 " +
    (128 + t * 115) +
    " C 190 " +
    (310 - t * 60) +
    " 322 " +
    (-30 + 285 * t) +
    " 482 " +
    (102 + 75 * t) +
    " S 704 " +
    (258 - 300 * t) +
    " 933 " +
    (32 + t * 180)
  );
});
const stars = Array.from({ length: 96 }, (_, i) => ({
  x: (i * 193) % 938,
  y: (i * i * 37) % 193,
  r: ((i % 4) + 1) * 0.32,
}));
</script>
<template>
  <svg
    class="orbit"
    viewBox="0 0 933 198"
    preserveAspectRatio="none"
    fill="none"
  >
    <defs>
      <linearGradient id="stroke" x1="0" y1="0" x2="1" y2="0">
        <stop stop-color="#889cff" stop-opacity=".03" />
        <stop offset=".38" stop-color="#add8ff" stop-opacity=".32" />
        <stop offset=".66" stop-color="#d7e7ff" stop-opacity=".85" />
        <stop offset="1" stop-color="#c6bdff" stop-opacity=".5" />
      </linearGradient>
    </defs>
    <circle
      v-for="s of stars"
      :key="s.x"
      :cx="s.x"
      :cy="s.y"
      :r="s.r"
      fill="white"
      opacity=".44"
    />
    <path
      v-for="(d, i) in waves"
      :key="i"
      :d="d"
      stroke="url(#stroke)"
      :stroke-opacity="i % 10 === 0 ? 0.94 : 0.48"
      :stroke-width="i % 10 === 0 ? 1.1 : 0.65"
    />
  </svg>
</template>
