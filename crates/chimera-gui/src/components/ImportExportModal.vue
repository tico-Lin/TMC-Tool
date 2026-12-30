<script setup lang="ts">
import { ref } from 'vue';
import type { ConfiguredModule, StandardProfileSchema } from '../types';
import { isModuleSupported } from '../modules/moduleRegistry';

const props = defineProps<{
    modules: ConfiguredModule[];
    goodScore: number;
    targetScore: number;
    profileName: string;
    profileDescription: string;
}>();

const emit = defineEmits<{
    (e: 'close'): void;
    (e: 'import', data: {
        name: string;
        description: string;
        modules: ConfiguredModule[];
        goodScore: number;
        targetScore: number;
    }): void;
}>();

const activeTab = ref<'export' | 'import'>('export');
const copied = ref(false);
const importText = ref('');
const importError = ref<string | null>(null);

const exportJson = () => {
    const schema: StandardProfileSchema = {
        $schema: 'https://project-chimera.dev/schemas/profile-v1.json',
        schemaVersion: '1.0',
        name: props.profileName,
        description: props.profileDescription,
        target: 'modular',
        gameVersion: '1.21',
        threads: 8,
        useGpu: false,
        bounds: null,
        scoreThresholds: {
            goodScore: props.goodScore,
            targetScore: props.targetScore
        },
        modules: props.modules
    };
    return JSON.stringify(schema, null, 2);
};

const copyExport = async () => {
    try {
        await navigator.clipboard.writeText(exportJson());
        copied.value = true;
        setTimeout(() => copied.value = false, 2000);
    } catch (e) {
        console.error(e);
    }
};

const downloadFile = () => {
    const blob = new Blob([exportJson()], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${props.profileName.replace(/\s+/g, '_') || 'chimera_profile'}.json`;
    a.click();
    URL.revokeObjectURL(url);
};

const handleImport = () => {
    importError.value = null;
    try {
        const parsed = JSON.parse(importText.value);
        if (!parsed.modules || !Array.isArray(parsed.modules)) {
            throw new Error('無效的配置檔：缺少 modules 陣列');
        }
        emit('import', {
            name: parsed.name || '匯入的自訂配置',
            description: parsed.description || '',
            modules: parsed.modules.filter((m: ConfiguredModule) => isModuleSupported(m.type)),
            goodScore: parsed.scoreThresholds?.goodScore ?? props.goodScore,
            targetScore: parsed.scoreThresholds?.targetScore ?? props.targetScore
        });
        emit('close');
    } catch (e: any) {
        importError.value = e.message || 'JSON 解析失敗，請確認內容格式正確';
    }
};

const handleFileUpload = (e: Event) => {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = (ev) => {
        importText.value = (ev.target?.result as string) || '';
    };
    reader.readAsText(file);
};
</script>

<template>
  <div class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center p-4">
    <div class="bg-white dark:bg-gray-800 rounded-2xl max-w-2xl w-full flex flex-col shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden">
      <!-- Header -->
      <div class="p-5 border-b border-gray-200 dark:border-gray-700 flex items-center justify-between">
        <div class="flex items-center gap-3">
          <span class="text-xl">📁</span>
          <h2 class="text-base font-black text-gray-900 dark:text-gray-100">配置匯入與匯出 (Import / Export)</h2>
        </div>
        <button @click="emit('close')" class="text-gray-400 hover:text-gray-600 dark:hover:text-gray-200 text-lg">✕</button>
      </div>

      <!-- Tab Switcher -->
      <div class="p-3 border-b border-gray-100 dark:border-gray-700 flex gap-2">
        <button 
          @click="activeTab = 'export'"
          class="flex-1 py-1.5 rounded-lg text-xs font-bold transition-colors"
          :class="activeTab === 'export' ? 'bg-blue-600 text-white' : 'bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300'"
        >
          匯出目前配置 (Export)
        </button>
        <button 
          @click="activeTab = 'import'"
          class="flex-1 py-1.5 rounded-lg text-xs font-bold transition-colors"
          :class="activeTab === 'import' ? 'bg-blue-600 text-white' : 'bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300'"
        >
          匯入自訂配置 (Import)
        </button>
      </div>

      <!-- Content -->
      <div class="p-5 flex-1 flex flex-col">
        <!-- Export Tab -->
        <div v-if="activeTab === 'export'" class="space-y-4">
          <p class="text-xs text-gray-500">標準 Chimera Profile JSON 規格，可直接分享給其他 TMC 玩家或保存於專案中：</p>
          <textarea 
            readonly 
            :value="exportJson()" 
            class="w-full h-64 p-3 font-mono text-xs border rounded-xl dark:bg-gray-900 dark:border-gray-700 leading-relaxed select-all"
          ></textarea>
          <div class="flex gap-3 justify-end">
            <button 
              @click="downloadFile" 
              class="px-4 py-2 border border-gray-300 dark:border-gray-600 rounded-xl text-xs font-bold hover:bg-gray-100 dark:hover:bg-gray-700 transition-colors"
            >
              下載 .json 檔案
            </button>
            <button 
              @click="copyExport" 
              class="px-4 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded-xl text-xs font-bold transition-colors shadow-sm"
            >
              {{ copied ? '已複製至剪貼簿！' : '複製到剪貼簿' }}
            </button>
          </div>
        </div>

        <!-- Import Tab -->
        <div v-else class="space-y-4">
          <div class="flex items-center justify-between">
            <p class="text-xs text-gray-500">請貼上 Chimera Profile JSON 或載入本地檔案：</p>
            <label class="text-xs text-blue-500 hover:underline cursor-pointer">
              上傳檔案
              <input type="file" accept=".json" @change="handleFileUpload" class="hidden" />
            </label>
          </div>
          <textarea 
            v-model="importText" 
            placeholder="在此貼上 Profile JSON 內容..."
            class="w-full h-64 p-3 font-mono text-xs border rounded-xl dark:bg-gray-900 dark:border-gray-700 leading-relaxed"
          ></textarea>
          <div v-if="importError" class="p-2.5 rounded-lg bg-red-50 text-red-600 border border-red-200 text-xs font-bold">
            {{ importError }}
          </div>
          <div class="flex justify-end gap-3">
            <button 
              @click="emit('close')" 
              class="px-4 py-2 border rounded-xl text-xs font-bold"
            >
              取消
            </button>
            <button 
              @click="handleImport" 
              class="px-5 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded-xl text-xs font-bold shadow-sm"
            >
              確認匯入
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

