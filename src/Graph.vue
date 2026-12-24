<script setup lang="ts">
import { computed } from "vue";
import { size } from "./nodes";
const p = defineProps<{ values: number[][] }>();
const max = computed(() => Math.max(1024, ...p.values.flat()) * 1.15);
const line = (k: number) =>
  p.values
    .map(
      (v, i) => (i ? "L" : "M") + i * 10 + " " + (82 - (80 * v[k]) / max.value),
    )
    .join(" ");
</script>
<template>
  <div class="chart">
    <svg viewBox="0 0 600 86" preserveAspectRatio="none" fill="none">
      <defs>
        <linearGradient id="area" x1="0" x2="0" y1="0" y2="1">
          <stop stop-color="#576cfb" stop-opacity=".28" />
          <stop offset="1" stop-color="#576cfb" stop-opacity=".015" />
        </linearGradient>
      </defs>
      <path
        v-for="y of [2, 28, 55, 82]"
        :key="y"
        :d="'M0 ' + y + ' h600'"
        stroke="currentColor"
        stroke-dasharray="4 5"
        opacity=".2"
      />
      <path :d="line(0) + ' L600 83 H0 Z'" fill="url(#area)" />
      <path
        :d="line(1)"
        stroke="#1cc5a2"
        stroke-width="2"
        vector-effect="non-scaling-stroke"
      />
      <path
        :d="line(0)"
        stroke="#6477ff"
        stroke-width="2"
        vector-effect="non-scaling-stroke"
      />
    </svg>
    <small v-if="max > 1200">{{ size(max) }}/s</small>
    <div class="space">
      <span>60 秒前</span><span>45 秒</span><span>30 秒</span><span>15 秒</span
      ><span>现在</span>
    </div>
  </div>
</template>
