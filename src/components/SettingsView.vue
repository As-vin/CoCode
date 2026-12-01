<script setup lang="ts">
import { Check, Sun, Moon, Database, FileText } from 'lucide-vue-next'
import type { Snapshot, Change } from '../desktop'
defineProps<{ page: string; data: Snapshot; busy: boolean }>()
defineEmits<{ change: [change: Change] }>()
const modes = [{id: 'silver', name: '雾银', icon: Sun}, {id: 'obsidian', name: '曜石', icon: Moon}] as const
</script>
<template>
  <section class="panel settings-panel" v-if="page === 'appearance'">
    <h2>视觉风格</h2><div class="appearance-mode"><strong>模式</strong>
    <div class="theme-options">
      <button v-for="mode in modes" :key="mode.id" class="mode" :class="{chosen: data.preferences.theme === mode.id}" :disabled="busy" :aria-pressed="data.preferences.theme === mode.id" @click="$emit('change',{setting:'theme',value:mode.id})">
        <span class="mini-window" :class="mode.id"><i/><b/><em/><em/></span>
        <span class="mode-name"><component :is="mode.icon" :size="16"/>{{ mode.name }}<Check v-if="data.preferences.theme === mode.id" :size="16"/></span>
      </button>
    </div>
    </div><div class="preference-row"><div><strong>减少动效</strong><p>简化菜单、浮层和页面的过渡效果。</p></div><button class="switch" role="switch" aria-label="减少动效" :aria-checked="data.preferences.reduceMotion" :disabled="busy" @click="$emit('change',{setting:'reduceMotion',value:!data.preferences.reduceMotion})"><i/></button></div>
  </section>
  <section v-else-if="page === 'storage'" class="panel settings-panel">
    <h2>本地文件</h2>
    <dl class="facts"><dt><Database :size="16"/> 工作区数据库</dt><dd>{{ data.databasePath }}</dd><dt><FileText :size="16"/> 桌面日志</dt><dd>{{ data.logPath }}</dd><dt>数据库结构版本</dt><dd>{{ data.schemaVersion }}</dd></dl>
  </section>
  <section v-else class="panel settings-panel"><h2>CoCode AI</h2><dl class="facts"><dt>桌面版本</dt><dd>{{ data.version }}</dd><dt>应用框架</dt><dd>Tauri 2 · Vue 3</dd><dt>本地存储</dt><dd>SQLite</dd></dl></section>
</template>
