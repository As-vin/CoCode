<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { FolderOpen, RefreshCw, Check, Trash2, X, Search, Layers3, Package, ListChecks, Plus, Sparkles, Play, Send } from 'lucide-vue-next'
import type { Projects, Project } from '../projects'
import type { Runtime } from '../runtime'
const props=defineProps<{projects:Projects;runtime:Runtime}>()
async function runSelected(){if(selected.value){await props.runtime.launch(selected.value.id);if(!props.runtime.error.value)drawer.value?.close();else error.value=props.runtime.error.value}}
const {list,selected,history,busy,error,preview}=props.projects
const drawer=ref<HTMLDialogElement>()
const overlay=ref<HTMLDialogElement>()
const mode=ref<'scan'|'preview'|'values'|'batch'|'remove'>('values')
const heading=ref('')
const eyebrow=ref('')
const values=ref<string[]>([])
const picked=ref<number[]>([])
const query=ref('')
const reportId=ref<number>()
const report=computed(()=>history.value.find(item=>item.id===reportId.value)??history.value[0])
const rows=computed(()=>list.value.filter(item=>[item.name,item.root,item.architecture,...item.languages,...item.frameworks].join(' ').toLowerCase().includes(query.value.trim().toLowerCase())))
const date=new Intl.DateTimeFormat('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit'})
watch(props.projects.detailRequested,value=>{if(value){props.projects.detailRequested.value=false;show(drawer.value)}})
watch(history,()=>reportId.value=history.value[0]?.id)
function show(panel:HTMLDialogElement|undefined){if(panel&&!panel.open)panel.showModal()}
async function open(id:number){try{await props.projects.open(id);show(drawer.value)}catch(reason){error.value=String(reason)}}
let unlisten:(()=>void)|undefined
onMounted(async()=>{
  unlisten=await listen<string>('project-import-scanning',event=>{mode.value='scan';eyebrow.value=event.payload;show(overlay.value)})
  await props.projects.load()
  if(props.projects.detailRequested.value){props.projects.detailRequested.value=false;show(drawer.value)}
  if(preview.value){mode.value='preview';eyebrow.value=preview.value.name;show(overlay.value)}
})
onUnmounted(()=>unlisten?.())
async function importProject(){
  const existing=await props.projects.importFolder()
  if(preview.value){mode.value='preview';eyebrow.value=preview.value.name;show(overlay.value)}
  else{overlay.value?.close();if(existing)show(drawer.value)}
}
async function dismiss(){
  if(busy.value)return
  if(mode.value==='preview'&&!await props.projects.finish(false))return
  overlay.value?.close()
}
async function confirm(){if(await props.projects.finish(true)){overlay.value?.close();show(drawer.value)}}
async function detail(item:Project,kind:'languages'|'frameworks'|'runtimes'|'dependencies'){
  await props.projects.open(item.id)
  heading.value={languages:'全部语言',frameworks:'全部框架',runtimes:'所需运行环境',dependencies:'项目依赖'}[kind]
  values.value=kind==='dependencies'?[...new Set(history.value[0]?.files.flatMap(file=>file.dependencies)??[])]:item[kind]
  eyebrow.value=item.name;mode.value='values';show(overlay.value)
}
function removePrompt(){if(!selected.value)return;eyebrow.value=selected.value.name;mode.value='remove';show(overlay.value)}
async function remove(){if(selected.value && await props.projects.remove(selected.value.id)){overlay.value?.close();drawer.value?.close()}}
function batch(){picked.value=[];mode.value='batch';eyebrow.value='所有项目';show(overlay.value)}
async function checkBatch(){const ids=[...picked.value];for(const id of ids){await props.projects.rescan(id);if(error.value)return}overlay.value?.close()}
const previewCards=computed(()=>{const result=preview.value?.result;return [
  ['开发语言',result?.languages[0],result?.languages.join(' · ')],['技术框架',result?.frameworks[0],result?.frameworks.join(' · ')],
  ['架构形态',result?.architecture],['运行环境',result?.runtimes?.join(' · ')],['项目类型',result?.projectType],['项目简介',result?.summary]
]})
</script>
<template>
<header class="projects-heading"><h1>所有项目<span aria-hidden="true">.</span></h1><div class="toolbar-actions">
<button class="project-action" :disabled="busy||!list.length" @click="batch"><ListChecks/>选择检测</button>
<button class="project-action" :disabled="busy" @click="importProject"><FolderOpen/>导入项目</button>
<a class="import-button" href="#studio/designs"><Plus/>设计项目</a></div></header>
<div class="list-tools"><label class="project-search"><Search :size="16"/><input v-model="query" type="search" aria-label="搜索项目、语言或框架" placeholder="搜索项目、语言或框架"/></label><span class="caption">{{rows.length}} 个项目</span></div>
<p v-if="error" role="alert" class="ai-failure">{{error}}</p>
<div class="projects-table-wrap"><table v-if="rows.length" class="projects-table"><colgroup><col v-for="(width,index) in [22.5,13.5,16,16,14,8,10]" :key="index" :style="{width:width+'%'}"/></colgroup>
<thead><tr><th v-for="label in ['项目','开发语言','技术框架','架构形态','运行环境','依赖','技术画像']" :key="label">{{label}}</th></tr></thead>
<tbody><tr v-for="item in rows" :key="item.id" @click="open(item.id)">
<td><button class="name-cell" @click.stop="open(item.id)"><span class="avatar"><Layers3 :size="16"/></span><span><strong>{{item.name}}</strong><small>{{item.root.split(/[\\/]/).pop()}}</small></span></button></td>
<td><button class="cell-link" @click.stop="detail(item,'languages')">{{item.languages[0]||'未识别'}}</button></td>
<td><button class="cell-link" @click.stop="detail(item,'frameworks')">{{item.frameworks[0]||'未识别'}}</button></td>
<td :title="item.architecture">{{item.architecture||'待检测'}}</td>
<td><button class="cell-link" @click.stop="detail(item,'runtimes')">{{item.runtimes[0]||'待检测'}}</button></td>
<td><button class="dep-count" @click.stop="detail(item,'dependencies')"><Package :size="14"/>{{item.dependencies??'—'}}</button></td>
<td><button class="profile-link" @click.stop="open(item.id)">查看</button></td>
</tr></tbody></table><div v-else class="empty"><FolderOpen/><strong>{{query?'未找到匹配项目':'尚未导入项目'}}</strong></div></div>
<Teleport to="body"><dialog ref="drawer" class="project-drawer" aria-labelledby="drawer-title" @click="event=>{if(event.target===drawer)drawer.close()}">
<article v-if="selected" class="project-detail"><header class="drawer-head"><div><span class="caption">项目技术信息</span><h2 id="drawer-title">{{selected.name}}</h2></div><button class="run-button"  :disabled="runtime.busy.value" @click="runSelected"><Play :size="15"/>运行</button></header>
<div class="drawer-scroll"><div class="folder-path"><FolderOpen :size="16"/><span>{{selected.root}}</span></div>
<section class="profile-section"><h3>项目简介</h3><p>{{report?.result?.summary||'尚未识别'}}</p></section>
<section class="profile-section"><h3>语言</h3><div class="tags"><span v-for="tag in report?.result?.languages" :key="tag">{{tag}}</span><small v-if="!report?.result?.languages.length">未识别</small></div></section>
<section class="profile-section"><h3>架构形态</h3><p>{{report?.result?.architecture||'尚未识别'}}</p></section>
<section class="profile-section"><h3>项目类型</h3><p>{{report?.result?.projectType||'尚未识别'}}</p></section>
<section class="profile-section"><h3>框架与运行环境</h3><div class="tags"><span v-for="tag in [...(report?.result?.frameworks??[]),...(report?.result?.runtimes??[])]" :key="tag">{{tag}}</span></div></section>
<section class="profile-section"><h3>检测记录</h3><select v-if="history.length" v-model="reportId" aria-label="检测记录"><option v-for="item in history" :key="item.id" :value="item.id">{{date.format(item.at*1000)}} · #{{item.id}}</option></select>
<p v-if="report?.error||error" class="ai-failure">{{report?.error||error}}</p><p v-if="report?.model">{{report.model}}</p>
<ul v-if="report?.result"><li v-for="line in [...report.result.evidence,...report.result.uncertainties]" :key="line">{{line}}</li></ul>
<details v-for="file in report?.files" :key="file.file"><summary>{{file.file}}</summary><p>{{file.dependencies.join('、')}}</p></details><p v-for="warning in report?.warnings" :key="warning">{{warning}}</p></section></div>
<footer class="drawer-footer"><button class="icon-link remove-project" aria-label="移除项目管理记录" @click="removePrompt"><Trash2 :size="15"/></button><button class="project-action" :disabled="busy" @click="projects.rescan(selected.id)"><Sparkles :size="16"/>{{busy?'检测中…':'AI 检测'}}</button><button class="import-button" disabled title="设计台项目交接待接入"><Send :size="15"/>发送至设计台</button></footer></article></dialog>
<dialog ref="overlay" class="glass-dialog" :class="{'import-review':mode==='preview'||mode==='scan'}" aria-labelledby="overlay-heading" @cancel.prevent="dismiss" @click="event=>{if(event.target===overlay)dismiss()}">
<div class="overlay-heading"><span class="eyebrow"><i/>{{eyebrow}}</span><h2 id="overlay-heading">{{mode==='preview'?'确认技术画像':mode==='scan'?'正在检测项目':mode==='batch'?'选择检测项目':mode==='remove'?'移除项目管理记录？':heading}}</h2></div>
<div v-if="mode==='scan'" class="scan-progress" role="status"><div><i/></div><p>正在读取工程清单并生成技术画像…</p></div>
<div v-if="mode==='preview'&&preview" class="review-body"><div class="review-path"><FolderOpen :size="16"/>{{preview.root}}</div><p v-if="preview.error" role="status">{{preview.error}}</p><div class="review-grid"><div v-for="card in previewCards" :key="card[0]"><span>{{card[0]}}</span><strong>{{card[1]||'未识别'}}</strong><small v-if="card[2]">{{card[2]}}</small></div></div><p v-for="warn in preview.warnings" :key="warn">{{warn}}</p></div>
<div v-if="mode==='values'" class="review-body value-list"><div v-for="value in values" :key="value">{{value}}</div><p v-if="!values.length">尚未识别</p></div>
<p v-if="mode==='remove'">移除后可重新导入，本地目录及项目文件会保留。</p>
<div v-if="mode==='batch'" class="review-body value-list"><label v-for="item in list" :key="item.id"><input type="checkbox" v-model="picked" :value="item.id" :disabled="busy"/>{{item.name}}</label></div>
<footer v-if="mode!=='scan'" class="review-actions"><p v-if="error" role="alert">{{error}}</p><button class="project-action" :disabled="busy" @click="dismiss">{{mode==='values'?'关闭':'取消'}}</button><button v-if="mode==='remove'" class="project-action remove-project" :disabled="busy" @click="remove">移除记录</button><button v-if="mode==='preview'" class="import-button" :disabled="busy" @click="confirm"><Check/>确认导入</button><button v-if="mode==='batch'" class="import-button" :disabled="busy||!picked.length" @click="checkBatch">{{busy?'正在检测…':'开始检测'}}</button></footer>
</dialog></Teleport>
</template>
<style scoped>
.projects-heading,.list-tools,.list-footer,.drawer-head,.drawer-footer,.project-action,.import-button,.dep-count,.profile-link,.name-cell,.folder-path,.project-search {display:flex;align-items:center}
.projects-heading,.list-tools,.drawer-head{justify-content:space-between;gap:16px}
.projects-heading h1{margin:0}.projects-heading h1 span{color:var(--accent)}
.import-button,.project-action,.profile-link{gap:7px;border-radius:6px;background:var(--surface);border:1px solid var(--strong-border);padding:8px 12px;color:var(--text);transition:background .14s ease,border-color .14s ease}
.import-button{background:var(--accent);color:var(--surface);border-color:var(--accent);font-weight:600}
.import-button:hover{filter:brightness(.95)}.profile-link:hover,.project-action:hover{background:var(--selected);border-color:var(--accent-border)}
.list-tools{margin:20px 0 12px}.project-search{width:min(360px,65%);height:36px;gap:8px;padding:0 11px;background:var(--surface);border:1px solid var(--strong-border);border-radius:7px;color:var(--muted)}
.project-search:focus-within{outline:2px solid var(--accent);outline-offset:1px}.project-search input{min-width:0;flex:1;font:inherit;color:var(--text);background:transparent;border:0;outline:0}
.projects-table-wrap{overflow-x:auto;border:1px solid var(--border);border-radius:10px;background:var(--surface)}
.projects-table{border-collapse:collapse;width:100%;table-layout:fixed;min-width:775px;text-align:left;font-size:13px}
.projects-table th,.projects-table td{padding:0 10px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.projects-table th{height:39px;background:var(--subtle);color:var(--secondary);font-size:12px;font-weight:600}
.projects-table th:first-child{width:22%}.projects-table th:nth-child(2){width:14%}.projects-table th:nth-child(3){width:18%}.projects-table th:nth-child(5){width:7%}.projects-table th:nth-child(6){width:12%}.projects-table th:last-child{width:15%}
.projects-table td{border-top:1px solid var(--border);height:64px;color:var(--secondary)}
.projects-table tbody tr{cursor:pointer;transition:background .14s ease}.projects-table tbody tr:hover,.projects-table tbody tr:focus-within{background:var(--selected)}
.name-cell{width:100%;min-width:0;text-align:left;padding:5px 0;gap:9px;color:var(--text)}
.avatar{display:grid;place-items:center;flex:none;width:30px;height:30px;border-radius:7px;background:var(--selected);color:var(--accent);border:1px solid var(--accent-border)}
.name-cell span:last-child,.name-cell small,.name-cell strong{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.name-cell strong{font-size:14px}.name-cell small{font-size:11px;color:var(--muted);margin-top:3px}
.dep-count{gap:5px}.profile-link{padding:5px 7px;color:var(--accent);font-size:12px}.projects-table time{font-variant-numeric:tabular-nums}
.list-footer{padding:12px 2px;color:var(--muted);font-size:12px}
.project-drawer{position:fixed;inset:48px 0 0 auto;margin:0;height:calc(100% - 48px);max-height:none;width:clamp(365px,36vw,465px);max-width:100%;padding:0;color:var(--text);border:1px solid var(--border);border-radius:12px 0 0 12px;background:color-mix(in srgb,var(--surface) 90%,transparent);backdrop-filter:blur(18px) saturate(1.2);box-shadow:var(--shadow);opacity:0;transform:translateX(28px);transition:transform .22s cubic-bezier(.2,.75,.25,1),opacity .18s ease,display .22s allow-discrete,overlay .22s allow-discrete}
.project-drawer[open]{opacity:1;transform:none}.project-drawer::backdrop{background:rgb(20 28 40 / .3);backdrop-filter:blur(6px);opacity:0;transition:opacity .18s ease,display .22s allow-discrete,overlay .22s allow-discrete}.project-drawer[open]::backdrop{opacity:1}
@starting-style{.project-drawer[open]{opacity:0;transform:translateX(28px)}.project-drawer[open]::backdrop{opacity:0}}
.project-detail{height:100%;display:grid;grid-template-rows:auto minmax(0,1fr) auto;overflow-wrap:anywhere}.drawer-head{padding:18px 22px;border-bottom:1px solid var(--border)}.drawer-head h2{margin-top:4px;font-size:22px}.drawer-scroll{overflow:auto;overscroll-behavior:contain;padding:0 22px 20px}
.folder-path{gap:8px;padding:14px 0;border-bottom:1px solid var(--border);font-size:12px;color:var(--secondary)}.folder-path svg{color:var(--accent);flex:none}
.drawer-footer{justify-content:flex-end;padding:12px 18px;border-top:1px solid var(--border);background:var(--surface)}
.project-toolbar{display:flex;align-items:center;justify-content:space-between;gap:12px}
.project-detail h3{font-size:15px;margin:18px 0 12px}.project-detail select{font:inherit;font-size:12px;color:var(--text);border:1px solid var(--border);border-radius:5px;background:var(--subtle);padding:5px}
.project-hint{padding:0 18px}.project-notes{display:grid;grid-template-columns:85px 1fr;gap:8px;margin:8px 0 18px}.project-notes dt{color:var(--secondary)}.project-notes dd{margin:0;white-space:pre-wrap}
.project-field{padding:8px 0}.project-field ul{padding-left:22px;margin:4px 0}.project-field span{margin-left:12px}
details{padding:8px 0;border-top:1px solid var(--border)}summary{cursor:pointer}summary svg{vertical-align:middle}details p{color:var(--secondary)}
.glass-dialog{color:var(--text);width:min(510px,90vw);max-height:85vh;padding:0;border:1px solid var(--strong-border);border-radius:12px;background:color-mix(in srgb,var(--surface) 82%,transparent);box-shadow:var(--shadow);backdrop-filter:blur(18px) saturate(1.2)}
.glass-dialog::backdrop{background:rgb(20 28 40 / .38);backdrop-filter:blur(6px)}
.glass-dialog[open]{animation:page-enter .16s ease}.glass-dialog footer{justify-content:flex-end}.glass-dialog input,.glass-dialog textarea{background:color-mix(in srgb,var(--surface) 75%,transparent)}

.toolbar-actions,.toolbar-actions a,.run-button,.tags,.review-actions,.eyebrow,.review-path{display:flex;align-items:center;gap:8px}
.toolbar-actions svg,.review-actions svg{width:16px;height:16px}.toolbar-actions button,.toolbar-actions a,.review-actions button{height:38px;padding:0 12px;font-weight:650}
.projects-heading h1{font-size:28px}.projects-table th{width:auto!important;font-size:13px;height:38px}.projects-table td{font-size:14px}.name-cell strong{font-size:16px;font-weight:700}.name-cell small{font-size:12px}.project-search{width:360px}
.cell-link{max-width:100%;padding:6px 3px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;border-radius:5px;color:var(--secondary)}.cell-link:hover,.dep-count:hover{color:var(--accent);background:var(--selected)}
.project-drawer{width:clamp(360px,39vw,440px);background:var(--surface)}.project-drawer::backdrop{top:48px;background:rgb(28 38 53 / .45);backdrop-filter:blur(18px)}
.profile-section{padding:16px 0;border-bottom:1px solid var(--border);font-size:14px}.profile-section h3{margin:0 0 10px}.profile-section p,.profile-section ul{margin:0;line-height:1.65;color:var(--secondary)}.profile-section ul{padding-inline-start:18px}
.tags{flex-wrap:wrap;gap:5px}.tags span{background:var(--selected);color:var(--accent);border:1px solid var(--accent-border);border-radius:4px;padding:5px 7px;font-size:12px}
.run-button{background:#347951;color:white;border-radius:6px;padding:10px;cursor:pointer}.drawer-footer .icon-link{margin-right:auto}
.glass-dialog{width:min(560px,92vw);padding:20px;box-sizing:border-box;background:color-mix(in srgb,var(--surface) 70%,transparent);border-color:color-mix(in srgb,var(--surface) 65%,transparent);transition:opacity .18s ease,transform .18s ease,display .18s allow-discrete,overlay .18s allow-discrete;opacity:0;transform:translateY(5px) scale(.99)}
.glass-dialog[open]{display:flex;flex-direction:column;gap:10px;opacity:1;transform:none;animation:none}.glass-dialog::backdrop{background:rgb(28 38 53 / .44);backdrop-filter:blur(18px)}
@starting-style{.glass-dialog[open]{opacity:0;transform:translateY(5px) scale(.99)}}
.glass-dialog.import-review{width:min(760px,92vw);height:min(50vh,520px);min-height:325px}.overlay-heading h2{font-size:20px;margin:8px 0 0}.eyebrow{font-size:13px;font-weight:600;color:var(--muted)}.eyebrow i{width:6px;height:6px;background:var(--accent);border-radius:2px;transform:rotate(45deg)}
.review-body,.scan-progress{min-height:0;flex:1;overflow:auto}.review-path,.review-grid>div,.value-list>div,.value-list>label{background:var(--surface);border:1px solid var(--border);border-radius:6px;padding:12px;color:var(--secondary)}
.review-grid{display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-top:14px}.review-grid>div{display:grid;gap:7px}.review-grid span,.review-grid small{font-size:12px}.review-grid strong{color:var(--text)}.value-list>label,.value-list>div{display:flex;gap:10px;margin-bottom:5px}
.review-actions{justify-content:flex-end;border-top:1px solid var(--border);padding-top:12px;margin-top:5px}.scan-progress{display:grid;align-content:center}.scan-progress>div{height:5px;border-radius:6px;overflow:hidden;background:var(--border)}.scan-progress i{display:block;height:100%;width:35%;background:var(--accent);animation:scanning 1.25s ease-in-out infinite alternate}@keyframes scanning{to{transform:translateX(185%)}}
.remove-project{color:var(--danger);border:1px solid color-mix(in srgb,var(--danger) 35%,transparent);background:color-mix(in srgb,var(--danger) 8%,var(--surface))}
</style>
