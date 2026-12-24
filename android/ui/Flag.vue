<script setup lang="ts">
import { computed } from "vue";
import { MapPin } from "lucide-vue-next";
import { country } from "./location";
const props = defineProps<{ code?: string }>();
const flags = import.meta.glob<string>(
  "../../node_modules/flag-icons/flags/4x3/*.svg",
  { eager: true, query: "?no-inline", import: "default" },
);
const src = computed(
  () =>
    flags[
      "../../node_modules/flag-icons/flags/4x3/" +
        String(props.code || "").toLowerCase() +
        ".svg"
    ],
);
</script>
<template>
  <img v-if="src" class="countryFlag" :src="src" :alt="country(code)" /><MapPin
    v-else
  />
</template>
<style scoped>
.countryFlag {
  width: 23px;
  height: 17px;
  border-radius: 3px;
  object-fit: cover;
  box-shadow: 0 0 0 1px #68759c30;
  flex: none;
  vertical-align: middle;
}
</style>
