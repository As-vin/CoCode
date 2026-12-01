<script setup lang="ts">
import { Activity as Pulse, Power, SlidersHorizontal } from 'lucide-vue-next'
import type { Activity } from '../desktop'
defineProps<{ entries: Activity[] }>()
const dateFormat = new Intl.DateTimeFormat('zh-CN', {month:'short', day:'numeric', hour:'2-digit', minute:'2-digit', hour12:false})
</script>
<template>
  <ul v-if="entries.length" class="events">
    <li v-for="item in entries" :key="item.id">
      <span class="event-icon"><component :is="item.message === '桌面工作台已启动' ? Power : SlidersHorizontal" :size="16"/></span>
      <span>{{ item.message }}</span>
      <time :datetime="new Date(item.at * 1000).toISOString()">{{ dateFormat.format(item.at * 1000) }}</time>
    </li>
  </ul>
  <div v-else class="empty"><Pulse/><span>暂无工作动态</span></div>
</template>
