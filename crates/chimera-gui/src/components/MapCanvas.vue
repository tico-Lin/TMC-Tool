<script setup lang="ts">
import SeedMapViewer from './SeedMapViewer.vue';
import type { SeedInfoDto, CoordinateBounds } from '../types';

defineProps<{
    candidate: SeedInfoDto | null;
    bounds?: CoordinateBounds | null;
}>();
</script>

<template>
  <SeedMapViewer :candidate="candidate" :initial-seed="candidate?.seed" :is-standalone="false" />
</template>
