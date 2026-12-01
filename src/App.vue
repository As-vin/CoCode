<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watchEffect } from 'vue'
import { ArrowUpRight, ChevronRight, Database, FolderOpen, Activity, LayoutDashboard, Settings2, CircleAlert, Monitor, PanelLeftClose, PanelLeftOpen, Sparkles, PencilRuler, Play } from 'lucide-vue-next'
import TitleBar from './components/TitleBar.vue'
import SettingsView from './components/SettingsView.vue'
import ActivityList from './components/ActivityList.vue'
import ProviderView from './components/ProviderView.vue'
import AnalysisPanel from './components/AnalysisPanel.vue'
import { useAi } from './ai'
import { useProjects } from './projects'
import { useRuntime } from './runtime'
import RunPage from './components/RunPage.vue'
import ProjectView from './components/ProjectView.vue'
import './ai.css'
import { readDesktop, savePreference, onWorkspaceChange, type Snapshot, type Change } from './desktop'
import { useNavigation } from './navigation'

const runtime=useRuntime()
const ai = useAi()
const projects = useProjects()
async function showProject(id:number) {
  try { await projects.open(id); projects.detailRequested.value=true; location.hash='projects/all' } catch(reason) { showError(String(reason)) }
}
const { module, page } = useNavigation()
const data = ref<Snapshot>()
const error = ref('')
const saving = ref(false)
const collapsed = ref(false)
const toast = ref('')
let timer: ReturnType<typeof setTimeout>
let release: (()=>void) | undefined
const theme = computed(()=>data.value?.preferences.theme ?? 'silver')
const shortcuts = [
  {label:'所有项目',href:'#projects/all',icon:FolderOpen},
  {label:'运行中',href:'#projects/running',icon:Play},
  {label:'设计中',href:'#studio/designs',icon:PencilRuler}
]
const emptyMessages: Record<string,string> = {
  all:'尚未导入项目', running:'暂无运行中的项目', overview:'环境扫描将在环境模块接入后提供',
  library:'素材库尚未接入', designs:'暂无设计项目', providers:'模型厂商配置尚未接入', resources:'外部资源尚未接入'
}
watchEffect(()=>{
  document.documentElement.dataset.theme = theme.value
  document.documentElement.dataset.motion = data.value?.preferences.reduceMotion ? 'reduced' : 'system'
})
function showError(message:string) { error.value = message }
let revision = 0
async function reload() {
  const ticket = ++revision
  try {
    const snapshot = await readDesktop()
    await projects.load()
    if (ticket === revision) { data.value = snapshot; error.value = '' }
  } catch(reason) { if(ticket === revision) showError(String(reason)) }
}
async function connect() {
  try {
    if (!release) release = await onWorkspaceChange(()=>{ void reload() })
    await reload()
  } catch(reason) { showError(String(reason)) }
}
async function changeSetting(change:Change) {
  if (saving.value) return
  saving.value = true
  try {
    const saved = await savePreference(change)
    revision++
    data.value = saved
    error.value = ''
    toast.value = '外观设置已保存'
    clearTimeout(timer)
    timer = setTimeout(()=>{ toast.value = '' },1800)
  } catch(reason) { showError(String(reason)) }
  finally { saving.value = false }
}
onMounted(connect)
onMounted(ai.load)
onUnmounted(()=>{ release?.(); clearTimeout(timer) })
const today = new Intl.DateTimeFormat('zh-CN',{month:'long',day:'numeric',weekday:'long'}).format(new Date())
</script>
<template>
<div class="app-shell" :class="{collapsed}">
  <TitleBar :projects="projects.list.value" @project="showProject" :section="module.id" :theme="theme" :busy="saving || !data" @error="showError" @toggle="changeSetting({setting:'theme',value:theme==='silver'?'obsidian':'silver'})"/>
  <aside class="sidebar">
    <nav aria-label="当前工作区">
      <a v-if="module.id!=='home'" href="#home/overview" title="工作台"><LayoutDashboard/><span>工作台</span></a>
      <a v-for="item in module.pages" :key="item[0]" :href="'#'+module.id+'/'+item[0]" :title="item[1]" :aria-current="page[0]===item[0]?'page':undefined"><component :is="item[2]"/><span>{{ module.id==='projects'&&item[0]==='running'?'正在运行':item[1] }}</span><small v-if="module.id==='projects'">{{item[0]==='all'?projects.list.value.length:runtime.running.value.length}}</small></a>
      <a v-if="module.id==='projects'" href="#studio/designs"><PencilRuler/><span>设计中项目</span></a>
      <a v-if="module.id==='settings'" href="#ai/providers"><Settings2/><span>AI 服务</span></a>
      <template v-if="module.id==='home'"><div class="side-rule"></div><a v-for="item in shortcuts" :key="item.href" :href="item.href" :title="item.label"><component :is="item.icon"/><span>{{ item.label }}</span></a></template>
    </nav>
    <div class="side-bottom"><a href="#settings/storage" class="machine-card" title="本地存储"><Monitor/><span><strong>Windows 本机</strong><small>本地工作区</small></span><i/></a><a href="#settings/appearance" title="设置"><Settings2/><span>设置</span></a></div>
  </aside>
  <main>
    <div v-if="error" class="error" role="alert"><CircleAlert :size="16"/><span>{{ error }}</span><button @click="connect">重试</button></div>
    <header v-if="!(module.id==='projects' && ['all','running'].includes(page[0]))" class="page-head"><div><h1>{{module.id==='settings'||module.id==='ai'?'设置':page[1]}}<span class="heading-period">.</span></h1><span v-if="module.id==='home'" class="page-date">{{today}}</span></div><label v-if="module.id==='home'&&page[0]==='overview'" class="model-choice"><Sparkles :size="15"/><select aria-label="工作台模型" :disabled="!ai.state.value.service||ai.busy.value" :value="ai.state.value.service?.selectedModel" @change="ai.choose(($event.target as HTMLSelectElement).value)"><option v-if="!ai.state.value.service">无可用模型</option><option v-for="model in ai.state.value.service?.models" :key="model">{{model}}</option></select></label></header>
    <p v-if="!data && !error" role="status">正在读取本地工作区…</p>
    <div v-if="data" class="page-content" :key="module.id+'/'+page[0]">
      <template v-if="module.id==='home' && page[0]==='overview'">
        <div class="dashboard">
          <section class="panel"><header class="panel-head"><h2><FolderOpen/>所有项目</h2><a href="#projects/all">查看全部 <ArrowUpRight/></a></header>
            <ul v-if="projects.list.value.length" class="events"><li v-for="project in projects.list.value.slice(0,6)" :key="project.id"><FolderOpen :size="16"/><button class="dash-project" @click="showProject(project.id)"><strong>{{project.name}}</strong><small>{{project.frameworks.join(' · ')||'待检测'}}</small></button></li></ul>
            <div v-else class="empty project-empty"><span class="empty-icon"><FolderOpen :size="27"/></span><strong>尚未导入项目</strong><a href="#projects/all">导入项目</a></div>
          </section>
          <section class="panel"><header class="panel-head"><h2><Activity/>工作动态</h2><a href="#home/activity">全部动态 <ArrowUpRight/></a></header><ActivityList :entries="data.activity.slice(0,5)"/></section>
        </div>
        <AnalysisPanel :ai="ai"/>
      </template>
      <section v-else-if="module.id==='home'" class="panel"><header class="panel-head"><h2>最近记录</h2><span class="caption">最近 {{ data.activity.length }} 条</span></header><ActivityList :entries="data.activity"/></section>
      <ProjectView v-else-if="module.id==='projects' && page[0]==='all'" :projects="projects" :runtime="runtime"/>
      <RunPage :projects="projects.list.value" @open-project="showProject" v-else-if="module.id==='projects' && page[0]==='running'" :runtime="runtime"/>
      <div v-else-if="module.id==='ai'||module.id==='settings'" class="settings-layout"><nav class="settings-nav" aria-label="设置分类"><a v-for="entry in [['外观','#settings/appearance'],['AI 服务','#ai/providers'],['存储与备份','#settings/storage'],['关于','#settings/about']]" :href="entry[1]" :key="entry[1]" :aria-current="entry[1]==='#'+module.id+'/'+page[0]?'page':undefined">{{entry[0]}}</a></nav><div><ProviderView v-if="module.id==='ai'" :ai="ai"/><SettingsView v-else :page="page[0]" :data="data" :busy="saving" @change="changeSetting"/></div></div>
      <section v-else class="panel module-empty"><div class="empty"><span class="empty-icon"><component :is="page[2]" :size="27"/></span><strong>{{ emptyMessages[page[0]] }}</strong></div></section>
    </div>
  </main>
  <Transition name="toast"><div v-if="toast" role="status" class="toast">{{ toast }}</div></Transition>
</div>
</template>
