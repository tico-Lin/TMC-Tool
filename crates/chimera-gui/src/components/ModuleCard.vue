<script setup lang="ts">
import { ref, computed } from 'vue';
import type { ConfiguredModule } from '../types';
import { MODULE_REGISTRY } from '../modules/moduleRegistry';

const props = defineProps<{
    module: ConfiguredModule;
    index: number;
}>();

const emit = defineEmits<{
    (e: 'update', val: ConfiguredModule): void;
    (e: 'remove', id: string): void;
}>();

const isExpanded = ref(true);

const metadata = computed(() => {
    return MODULE_REGISTRY[props.module.type];
});

const updateParam = (key: string, value: any) => {
    emit('update', {
        ...props.module,
        params: {
            ...props.module.params,
            [key]: value
        }
    });
};

const toggleEnabled = () => {
    emit('update', {
        ...props.module,
        enabled: !props.module.enabled
    });
};
</script>

<template>
  <div 
    class="border rounded-xl transition-all duration-200 bg-white dark:bg-gray-800 shadow-sm overflow-hidden"
    :class="[
        module.enabled 
            ? 'border-gray-300 dark:border-gray-700 hover:border-blue-400 dark:hover:border-blue-500' 
            : 'border-gray-200 dark:border-gray-800 opacity-60 bg-gray-50 dark:bg-gray-850'
    ]"
  >
    <!-- Header -->
    <div class="p-3.5 flex items-center justify-between border-b border-gray-100 dark:border-gray-700/60 bg-gray-50/50 dark:bg-gray-800/50">
      <div class="flex items-center gap-3">
        <!-- Enable toggle checkbox -->
        <input 
          type="checkbox" 
          :checked="module.enabled" 
          @change="toggleEnabled"
          class="w-4 h-4 text-blue-600 rounded focus:ring-blue-500 cursor-pointer"
        />

        <!-- Module Icon -->
        <span class="text-xl">{{ metadata?.icon || '🧩' }}</span>

        <div>
          <div class="flex items-center gap-2">
            <span class="font-bold text-sm text-gray-800 dark:text-gray-100">
              {{ module.alias || metadata?.name || module.type }}
            </span>
            <span 
              class="text-[10px] px-1.5 py-0.5 rounded font-mono border"
              :class="metadata?.badgeColor || 'bg-gray-200 text-gray-700'"
            >
              {{ module.type }}
            </span>
          </div>
          <p class="text-xs text-gray-500 dark:text-gray-400 line-clamp-1 mt-0.5">
            {{ metadata?.summary }}
          </p>
        </div>
      </div>

      <!-- Actions -->
      <div class="flex items-center gap-2">
        <button 
          @click="isExpanded = !isExpanded" 
          class="text-xs px-2 py-1 rounded bg-gray-200 dark:bg-gray-700 hover:bg-gray-300 dark:hover:bg-gray-600 text-gray-700 dark:text-gray-300 font-medium transition-colors"
        >
          {{ isExpanded ? '收合' : '展開參數' }}
        </button>
        <button 
          @click="emit('remove', module.id)" 
          class="text-xs px-2 py-1 rounded bg-red-50 hover:bg-red-100 dark:bg-red-950/40 dark:hover:bg-red-900/60 text-red-600 dark:text-red-400 font-medium transition-colors"
          title="移除模組"
        >
          ✕
        </button>
      </div>
    </div>

    <!-- Parameter Config Body -->
    <div v-show="isExpanded" class="p-4 space-y-4">
      <!-- Mechanics Note & Formula -->
      <div v-if="metadata" class="p-2.5 rounded-lg bg-blue-50/50 dark:bg-blue-950/20 border border-blue-100 dark:border-blue-900/40 text-xs text-blue-900 dark:text-blue-300 flex flex-col gap-1">
        <div class="flex items-center justify-between">
          <span class="font-bold">數學計分公式:</span>
          <code class="font-mono bg-white dark:bg-gray-900 px-1.5 py-0.5 rounded border border-blue-200 dark:border-blue-800 text-[11px]">{{ metadata.formulaDisplay }}</code>
        </div>
        <p class="text-gray-600 dark:text-gray-400 text-[11px] leading-relaxed">{{ metadata.mcMechanics }}</p>
      </div>

      <!-- Fields Grid -->
      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div v-for="field in metadata?.paramFields || []" :key="field.key" class="space-y-1">
          <div class="flex items-center justify-between">
            <label class="text-xs font-bold text-gray-700 dark:text-gray-300">
              {{ field.label }}
            </label>
            <span v-if="field.unit" class="text-[10px] text-gray-400 font-mono">{{ field.unit }}</span>
          </div>

          <!-- Number Field -->
          <div v-if="field.type === 'number'" class="flex items-center gap-2">
            <input 
              type="range"
              :min="field.min ?? 0"
              :max="field.max ?? 100"
              :step="field.step ?? 1"
              :value="(module.params as any)[field.key]"
              @input="updateParam(field.key, parseFloat(($event.target as HTMLInputElement).value))"
              class="flex-1 accent-blue-600"
            />
            <input 
              type="number"
              :step="field.step ?? 1"
              :min="field.min"
              :max="field.max"
              :value="(module.params as any)[field.key]"
              @input="updateParam(field.key, parseFloat(($event.target as HTMLInputElement).value))"
              class="w-18 p-1.5 text-xs text-right border rounded-lg dark:bg-gray-900 dark:border-gray-700 font-mono font-bold"
            />
          </div>

          <!-- Boolean Field -->
          <div v-else-if="field.type === 'boolean'" class="flex items-center gap-2 pt-1">
            <input 
              type="checkbox"
              :checked="(module.params as any)[field.key]"
              @change="updateParam(field.key, ($event.target as HTMLInputElement).checked)"
              class="w-4 h-4 text-blue-600 rounded"
            />
            <span class="text-xs text-gray-600 dark:text-gray-400">{{ field.description }}</span>
          </div>

          <p class="text-[10px] text-gray-400">{{ field.description }}</p>
        </div>
      </div>
    </div>
  </div>
</template>
