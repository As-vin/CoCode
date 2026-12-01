<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Play, Square, Download, Stethoscope, Activity, Database, ChevronRight, Copy, Search, FolderOpen, Layers3, ScrollText } from 'lucide-vue-next'
import { labels, type Runtime, type Detail } from '../runtime'
import type { Project } from '../projects'
const props = defineProps<{runtime:Runtime; projects:Project[]}>()
const emit = defineEmits<{openProject:[id:number]}>()
const {sessions,current,selection}=props.runtime
const detail=ref<Detail>(),tab=ref('steps'),message=ref(''),working=ref(false),question=ref('请根据本次启停过程和日志诊断原因，并给出修复建议。')
const logPanel=ref<HTMLElement>()
const diagnosing=ref(false)
let disposed=false,timer:ReturnType<typeof setTimeout>
async function refresh(){
  const id=selection.value
  if(!id)return
  const next=await invoke<Detail>('runtime_detail',{id})
  if(disposed||selection.value!==id)return
  const panel=logPanel.value
  const follow=!panel||panel.scrollHeight-panel.scrollTop-panel.clientHeight<24
  detail.value=next
  if(follow){await nextTick();if(logPanel.value)logPanel.value.scrollTop=logPanel.value.scrollHeight}
}
async function poll(){try{await refresh()}catch(reason){message.value=String(reason)}if(!disposed)timer=setTimeout(poll,850)}
onMounted(poll);onUnmounted(()=>{disposed=true;clearTimeout(timer)})
watch(selection,()=>{detail.value=undefined;message.value='';diagnosing.value=false;tab.value='steps';void refresh().catch(reason=>message.value=String(reason))})
watch([() => current.value?.id, () => current.value?.status], ([, status]) => {
  if (status === 'running') tab.value = 'logs'
  if (status === 'failed') {
    tab.value = 'steps'
    diagnosing.value = true
  }
}, {immediate:true})
async function navigatorCopy(text:string){try{await navigator.clipboard.writeText(text);message.value='地址已复制'}catch{message.value='请选中地址复制'}}
async function action(kind:'stop'|'export'|'diagnose'){
  if(!current.value||working.value)return
  const {id,project}=current.value;working.value=true;message.value=''
  try{
    if(kind==='stop'){await invoke('stop_project',{project});message.value='已请求停止'}
    if(kind==='export' && await invoke('export_run_log',{id}))message.value='完整日志已保存'
    if(kind==='diagnose'){await invoke('diagnose_run',{id,question:question.value});await refresh()}
  }catch(reason){message.value=String(reason)}finally{working.value=false}
}
const tabs = [
  {key:'steps', label:'启动过程', icon:Activity},
  {key:'logs', label:'运行日志', icon:ScrollText},
  {key:'resources', label:'运行环境', icon:Database},
]
const search = ref('')
const steps = computed(() => (detail.value?.steps || '').trimEnd().split('\n').filter(Boolean).map(line => {
  const match = /^(\d{2}:\d{2}:\d{2})\s+(.*)$/.exec(line)
  return {time: match?.[1], text: match?.[2] ?? line}
}))
const logs = computed(() => (detail.value?.log || '').replace(/\x1b\[[0-9;]*m/g, '').trimEnd().split(/\r?\n/).filter(Boolean))
const resources = computed(() => detail.value?.resources ?? [])
const isActive = (status:string) => ['starting','running','stopping'].includes(status)
const rows = computed(() => sessions.value.map(session => ({
  ...session, profile:props.projects.find(project => project.id === session.project),
})).filter(row => [row.name,...row.profile?.languages ?? [],...row.profile?.frameworks ?? []]
  .join(' ').toLowerCase().includes(search.value.trim().toLowerCase())))
const groups = computed(() => [
  {title:'正在运行', items:rows.value.filter(row => isActive(row.status))},
  {title:'最近启停', items:rows.value.filter(row => !isActive(row.status))},
])
function moveTab(event:KeyboardEvent, index:number) {
  const destination:Record<string,number> = {ArrowLeft:(index+2)%3,ArrowRight:(index+1)%3,Home:0,End:2}
  const next = destination[event.key]
  if (next === undefined) return
  event.preventDefault()
  tab.value = tabs[next].key
  document.getElementById('run-tab-'+tab.value)?.focus()
}
const dateFormat = new Intl.DateTimeFormat('zh-CN',{month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',second:'2-digit',hour12:false})
function startedAt(time:number) { return dateFormat.format(time*1000) }
</script>
<template>
  <section v-if="current" class="run-page">
    <header class="run-page-heading">
      <div class="run-heading-copy">
        <nav class="run-breadcrumbs" aria-label="页面位置">
          <a href="#projects/all">项目</a><ChevronRight :size="14"/>
          <button v-if="projects.some(project=>project.id===current?.project)" @click="emit('openProject',current.project)">{{ current.name }}</button>
          <span v-else>{{ current.name }}</span><ChevronRight :size="14"/>
          <a class="breadcrumb-current" href="#projects/running">正在运行</a>
        </nav>
        <div class="run-title-row">
          <h1 :title="current.name">{{current.name}}</h1>
          <span class="run-state-badge" :class="current.status" role="status"><i/>{{labels[current.status]}}</span>
        </div>
        <span class="run-meta">启动于 {{startedAt(current.started)}}</span>
      </div>
      <button v-if="isActive(current.status)" class="button-danger" :disabled="working || current.status==='stopping'" @click="action('stop')"><Square :size="14"/>停止</button>
      <button v-else class="primary" :disabled="runtime.busy.value" @click="runtime.launch(current.project)"><Play :size="15"/>运行项目</button>
    </header>

    <div class="run-tabs" role="tablist" aria-label="项目运行视图">
      <button v-for="(item,index) in tabs" :id="'run-tab-'+item.key" :key="item.key" class="run-tab" :class="{active:tab===item.key}"
        role="tab" :tabindex="tab===item.key?0:-1" :aria-selected="tab===item.key" :aria-controls="'run-panel-'+item.key" @keydown="moveTab($event,index)" @click="tab=item.key">
        <component :is="item.icon" :size="15"/>{{item.label}}
        <span v-if="item.key!=='steps'" class="run-tab-count">{{item.key==='logs'?logs.length:resources.length}}</span>
        <i v-else-if="current.status==='starting'" class="run-tab-indicator"/>
      </button>
    </div>
    <section :id="'run-panel-'+tab" :key="tab" role="tabpanel" :aria-labelledby="'run-tab-'+tab" tabindex="0" class="run-tab-panel" :class="{'run-log-panel':tab==='logs'}">
      <template v-if="tab==='steps'">
        <header class="run-panel-toolbar"><h2>启动过程</h2><button class="outline-button" :aria-expanded="diagnosing" @click="diagnosing=!diagnosing"><Stethoscope :size="15"/>项目诊断</button></header>
        <div v-if="current.status==='failed'" class="run-failure-banner" role="alert"><strong>启动未完成</strong><span>{{steps.at(-1)?.text}}</span></div>
        <ol class="run-flow-list">
          <li v-for="(entry,index) in steps" :key="index" :class="{latest:index===steps.length-1}"><i/><span>{{entry.text}}</span><time>{{entry.time}}</time></li>
          <li v-if="current.status==='starting'" class="run-flow-pending"><i/><span>等待启动反馈…</span></li>
        </ol>
        <form v-if="diagnosing" class="ai-form" @submit.prevent="action('diagnose')">
          <pre v-if="detail?.diagnosis" tabindex="0">{{detail.diagnosis}}</pre>
          <label>诊断问题<textarea v-model="question" rows="2"/></label>
          <span class="caption">将本次启停记录、最近日志和问题发送至当前模型。</span>
          <div class="ai-actions"><button class="primary" :disabled="working||!question.trim()">{{working?'处理中…':'发送诊断'}}</button></div>
        </form>
      </template>
      <template v-else-if="tab==='logs'">
        <header class="run-panel-toolbar"><div class="run-panel-title"><h2>运行日志</h2><small>最近 {{logs.length}} 行</small></div>
          <button class="outline-button" @click="action('export')" :disabled="working"><Download :size="15"/>下载完整日志</button></header>
        <div ref="logPanel" class="run-page-log-list" aria-label="业务日志" tabindex="0">
          <code v-for="(line,index) in logs" :key="index">{{line}}</code>
          <span v-if="!logs.length" class="run-meta">暂无业务输出</span>
          <div v-if="isActive(current.status)" class="run-log-waiting"><i/>等待新日志</div>
        </div>
      </template>
      <template v-else>
        <header class="run-panel-toolbar"><div class="run-panel-title"><h2>运行环境</h2><small>{{resources.length}} 项关联资源</small></div></header>
        <div v-if="resources.length" class="run-resource-list">
          <article v-for="address in resources" :key="address" class="run-resource-card">
            <div class="run-resource-top"><strong>{{address.split(':')[0]}}</strong><button class="icon-link" :title="'复制 '+address" :aria-label="'复制 '+address" @click="navigatorCopy(address)"><Copy :size="15"/></button></div>
            <code class="run-resource-address">{{address}}</code>
          </article>
        </div>
        <div v-else class="run-panel-empty"><Database :size="20"/>本次日志暂未报告依赖资源</div>
      </template>
    </section>
  </section>
  <section v-else class="run-index">
    <header class="page-head"><h1>正在运行<span class="heading-period">.</span></h1></header>
    <div class="index-tools"><label><Search :size="16"/><input v-model="search" aria-label="搜索项目、语言或框架" placeholder="搜索项目、语言或框架"/></label><span>{{groups[0].items.length}} 个活动项目</span></div>
    <section v-for="(group,index) in groups" :key="group.title" v-show="!index || group.items.length">
      <h2 v-if="index">{{group.title}}</h2>
      <div v-if="group.items.length" class="run-table">
        <div class="run-table-row column-head"><span>项目</span><span>开发语言</span><span>技术框架</span><span>状态</span><span>启动时间</span></div>
        <a v-for="row in group.items" :key="row.id" :href="'#projects/running/'+row.id" class="run-table-row">
          <strong><i><Layers3 :size="16"/></i>{{row.name}}</strong><span>{{row.profile?.languages.join(' · ')||'—'}}</span>
          <span>{{row.profile?.frameworks.join(' · ')||'—'}}</span><span><b class="run-state-badge" :class="row.status"><i/>{{labels[row.status]}}</b></span>
          <time>{{startedAt(row.started)}} <ChevronRight :size="14"/></time>
        </a>
      </div>
      <div v-else class="run-panel-empty panel"><FolderOpen :size="23"/>{{search?'没有匹配的活动项目':'暂无运行中的项目'}}<a href="#projects/all">查看所有项目 →</a></div>
    </section>
  </section>
  <p v-if="message||runtime.error.value" role="status">{{message||runtime.error.value}}</p>
</template>
<style scoped src="./run-page.css"></style>

