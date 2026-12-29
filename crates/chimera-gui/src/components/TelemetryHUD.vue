<script setup lang="ts">
import type { TelemetryDto } from '../types';
import { useI18n } from 'vue-i18n';

const { t } = useI18n();
defineProps<{
    telemetry: TelemetryDto;
}>();
</script>

<template>
  <div class="flex gap-4 text-xs font-mono">
    <div class="flex items-center gap-1 text-gray-500">
        <span class="uppercase">{{ t('progress') }}:</span>
        <span class="text-gray-900 dark:text-gray-100">{{ (telemetry.seeds_evaluated).toLocaleString() }}</span>
    </div>
    <div class="flex items-center gap-1 text-gray-500">
        <span class="uppercase">{{ t('throughput') }}:</span>
        <span class="text-green-500">{{ telemetry.seeds_per_sec.toExponential(2) }}</span>
    </div>
  </div>
</template>
