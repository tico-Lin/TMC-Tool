<script setup lang="ts">
defineEmits<{
    (e: 'close'): void;
}>();

const schemaText = `{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "title": "ChimeraSearchProfile",
  "description": "Project Chimera Minecraft Seed Finding Profile Specification",
  "type": "object",
  "properties": {
    "name": { "type": "string" },
    "description": { "type": "string" },
    "target": { "type": "string", "enum": ["modular", "quad-witch", "quad-monument", "fortress"] },
    "gameVersion": { "type": "string", "enum": ["1.12.2", "1.16.5", "1.18.2", "1.20.4", "1.21"] },
    "threads": { "type": "integer", "minimum": 1 },
    "bounds": {
      "type": ["object", "null"],
      "properties": {
        "min_x": { "type": "integer" },
        "max_x": { "type": "integer" },
        "min_z": { "type": "integer" },
        "max_z": { "type": "integer" }
      }
    },
    "scoreThresholds": {
      "type": "object",
      "properties": {
        "goodScore": { "type": "number" },
        "targetScore": { "type": "number" }
      }
    },
    "modules": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "id": { "type": "string" },
          "type": {
            "type": "string",
            "enum": [
              "PillagerOutpost",
              "WitchHut",
              "MultiSpawner",
              "FortressCrossroads",
              "BlazeSpawner",
              "SlimeProductivity",
              "DistancePenalty",
              "TwelveEyePortal"
            ]
          },
          "enabled": { "type": "boolean" },
          "alias": { "type": "string" },
          "params": { "type": "object" }
        },
        "required": ["id", "type", "enabled", "params"]
      }
    }
  },
  "required": ["name", "modules"]
}`;
</script>

<template>
  <div class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center p-4">
    <div class="bg-white dark:bg-gray-800 rounded-2xl max-w-2xl w-full flex flex-col shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden">
      <div class="p-5 border-b border-gray-200 dark:border-gray-700 flex items-center justify-between">
        <div class="flex items-center gap-3">
          <span class="text-xl">📜</span>
          <h2 class="text-base font-black text-gray-900 dark:text-gray-100">規格標準定義 (Schema Specification)</h2>
        </div>
        <button @click="$emit('close')" class="text-gray-400 hover:text-gray-600 dark:hover:text-gray-200 text-lg">✕</button>
      </div>

      <div class="p-5 space-y-3">
        <p class="text-xs text-gray-500">本架構遵循 JSON Schema Draft 7 標準，支援任意 TMC 外部工具（如 Cubiomes、Amidst 自訂適配器）整合：</p>
        <pre class="w-full h-80 p-3 font-mono text-[11px] border rounded-xl dark:bg-gray-900 dark:border-gray-700 overflow-auto text-blue-400 select-all leading-relaxed">{{ schemaText }}</pre>
      </div>

      <div class="p-4 border-t border-gray-100 dark:border-gray-700 flex justify-end">
        <button @click="$emit('close')" class="px-5 py-2 bg-blue-600 text-white rounded-xl text-xs font-bold shadow-sm">
          關閉
        </button>
      </div>
    </div>
  </div>
</template>

