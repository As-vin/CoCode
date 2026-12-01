<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Minus, Square, Copy, X, Moon, Sun, Search, ArrowLeft, ArrowRight, ChevronDown } from 'lucide-vue-next'
import { modules } from '../navigation'
import type { Theme } from '../desktop'
const props=defineProps<{ section:string; theme:Theme; busy:boolean; projects:{id:number;name:string}[] }>()
const emit = defineEmits<{ toggle: []; project:[id:number]; error: [message:string] }>()
const menu=ref('')
const search=ref<HTMLDialogElement>()
const term=ref('')
const trail=ref([location.hash||'#home/overview'])
const position=ref(0)
let travelling=false
function track(){
  menu.value=''
  if(travelling){travelling=false;return}
  trail.value.splice(position.value+1,Infinity,location.hash);position.value++
}
function move(delta:number){position.value+=delta;travelling=true;location.hash=trail.value[position.value]}
function locationHash(path:string){location.hash=path;menu.value=''}
function openSearch(){term.value='';menu.value='';search.value?.showModal()}
function outside(event:PointerEvent){if(!(event.target as Element).closest('.module-menu'))menu.value=''}
function keys(event:KeyboardEvent){if(event.key==='Escape')menu.value='';if(event.ctrlKey && event.key.toLowerCase()==='k'){event.preventDefault();openSearch()}}
const results=computed(()=>[
  ...props.projects.map(project=>({label:project.name,category:'项目',action:()=>emit('project',project.id)})),
  ...modules.flatMap(item=>item.pages.map(page=>({label:page[1],category:item.label,action:()=>{location.hash=item.id+'/'+page[0]}})))
].filter(item=>(item.label+item.category).toLowerCase().includes(term.value.toLowerCase())))
function select(action:()=>void){search.value?.close();action()}
onMounted(()=>{window.addEventListener('hashchange',track);window.addEventListener('pointerdown',outside);window.addEventListener('keydown',keys)})
onUnmounted(()=>{window.removeEventListener('hashchange',track);window.removeEventListener('pointerdown',outside);window.removeEventListener('keydown',keys)})
const maximized = ref(false)
let release: (()=>void) | undefined
onMounted(async () => {
  try {
    const win = getCurrentWindow()
    maximized.value = await win.isMaximized()
    release = await win.onResized(async () => { maximized.value = await win.isMaximized() })
  } catch (error) { emit('error', String(error)) }
})
onUnmounted(()=>release?.())
async function control(action: 'minimize'|'toggleMaximize'|'close') {
  try { await getCurrentWindow()[action]() } catch(error) { emit('error',String(error)) }
}
</script>
<template>
<header class="titlebar" data-tauri-drag-region>
  <a href="#home/overview" class="brand"><span class="brand-mark" aria-hidden="true"><i/><i/><i/><i/></span>CoCode AI</a>
  <div class="toolbar-history"><button class="icon-link" aria-label="后退" :disabled="position===0" @click="move(-1)"><ArrowLeft :size="16"/></button><button class="icon-link" aria-label="前进" :disabled="position===trail.length-1" @click="move(1)"><ArrowRight :size="16"/></button></div>
  <nav class="global-nav" aria-label="应用模块"><div v-for="item in modules.filter(entry=>['projects','environment','assets','studio','discover'].includes(entry.id))" :key="item.id" class="module-menu">
    <button :class="{active:section===item.id}" :aria-expanded="menu===item.id" @click="item.id==='studio'||item.id==='discover'?(locationHash(item.id+'/'+item.pages[0][0])):(menu=menu===item.id?'':item.id)">{{item.id==='assets'?'资源库':item.label}}<ChevronDown v-if="!['studio','discover'].includes(item.id)" :size="13"/></button>
    <Transition name="menu"><div v-if="menu===item.id" class="menu-sheet"><a v-for="page in item.pages" :key="page[0]" :href="'#'+item.id+'/'+page[0]" @click="menu=''"><component :is="page[2]" :size="16"/>{{page[1]}}</a></div></Transition>
  </div></nav>
  <div class="drag-space" data-tauri-drag-region></div>
  <button class="search-trigger" @click="openSearch"><Search :size="16"/>全局搜索</button>
  <button class="theme-toggle" :disabled="busy" title="切换主题" @click="emit('toggle')"><component :is="theme==='silver'?Sun:Moon" :size="15"/>{{ theme==='silver'?'雾银':'曜石' }}</button>
  <div class="window-buttons"><button aria-label="最小化" @click="control('minimize')"><Minus/></button><button :aria-label="maximized?'还原':'最大化'" @click="control('toggleMaximize')"><component :is="maximized?Copy:Square"/></button><button class="close" aria-label="关闭" @click="control('close')"><X/></button></div>
</header>
<Teleport to="body"><dialog ref="search" class="global-search-sheet" @click="event=>{if(event.target===search)search.close()}"><label><Search :size="18"/><input v-model="term" autofocus aria-label="全局搜索" placeholder="搜索项目、页面或操作" @keydown.enter="results[0]&&select(results[0].action)"/></label><div class="search-results"><button v-for="item in results" :key="item.category+item.label" @click="select(item.action)">{{item.label}}<small>{{item.category}}</small></button><p v-if="!results.length">没有匹配结果</p></div></dialog></Teleport>
</template>
