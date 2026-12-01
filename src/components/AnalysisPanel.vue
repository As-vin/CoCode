<script setup lang="ts">
import { ref } from 'vue'
import { Sparkles, History } from 'lucide-vue-next'
import type { Ai } from '../ai'
const props=defineProps<{ai:Ai}>()
const {state,busy,error,draft,selectedId,active}=props.ai
const history=ref(false)
const labels={languages:'语言',frameworks:'框架',evidence:'判断依据',uncertainties:'待确认项'} as const
const time=new Intl.DateTimeFormat('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',second:'2-digit'})
async function choose(event:Event) {
  const el=event.target as HTMLSelectElement
  if(!await props.ai.choose(el.value)) el.value=state.value.service?.selectedModel ?? ''
}
</script>
<template>
<section class="panel ai-panel"><header class="panel-head"><h2><Sparkles/>技术栈分析</h2><a href="#ai/providers">配置服务</a></header>
  <div class="ai-form">
    <label v-if="state.service">工作台模型<select :value="state.service.selectedModel" @change="choose" :disabled="busy"><option v-for="model in state.service.models" :key="model">{{ model }}</option></select></label>
    <p v-else class="caption">请先在 AI 服务中连接模型。</p>
    <label>项目配置<textarea v-model="draft" rows="4" placeholder="粘贴 package.json、pom.xml 或其他项目配置片段" :disabled="busy"/></label>
    <div class="ai-actions"><button class="primary" :disabled="busy || !state.service || !draft.trim()" @click="ai.analyze(draft)">{{ busy?'处理中…':'分析技术栈' }}</button><span class="caption">提交后，配置内容将发送至所选模型并保存在本机。</span></div>
    <p v-if="error" role="alert" class="ai-failure">{{ error }}</p>
  </div>
</section>
<section class="panel ai-panel"><header class="panel-head"><h2><History/>执行记录</h2><button v-if="state.runs.length" @click="history=!history" :aria-expanded="history">{{ history?'收起列表':'最近记录（'+state.runs.length+'）' }}</button></header>
  <ul v-if="history" class="run-list"><li v-for="run in state.runs" :key="run.id"><button :aria-pressed="active?.id===run.id" @click="selectedId=run.id"><span>{{time.format(run.at*1000)}} · {{run.model}}</span><strong>{{run.error?'失败':'完成'}}</strong></button></li></ul>
  <article v-if="active" class="ai-form">
    <div class="run-meta"><strong>{{active.model}}</strong><span>{{time.format(active.at*1000)}}</span><span>{{active.elapsedMs}} ms</span><code>{{active.instruction}}</code></div>
    <p class="caption">{{active.endpoint}}</p>
    <template v-if="active.result"><div v-for="(label,field) in labels" :key="field"><strong>{{label}}</strong><ul v-if="active.result[field].length"><li v-for="(value,index) in active.result[field]" :key="index">{{value}}</li></ul><p v-else class="caption">无</p></div></template>
    <template v-if="active.error"><p class="ai-failure" role="alert">{{active.error}}</p><div><button class="secondary" :disabled="busy || !state.service" @click="ai.analyze(active.input)">用当前模型重试</button></div></template>
    <details><summary>查看本次输入</summary><pre>{{active.input}}</pre></details>
  </article>
  <p v-else class="ai-form caption">暂无执行记录</p>
</section>
</template>
