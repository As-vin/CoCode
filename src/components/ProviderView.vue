<script setup lang="ts">
import { ref, watch } from 'vue'
import { Cable, Check } from 'lucide-vue-next'
import type { Ai } from '../ai'
const props = defineProps<{ ai:Ai }>()
const {state,error,busy} = props.ai
const form=ref<HTMLDialogElement>()
const endpoint=ref(state.value.service?.endpoint ?? '')
const key=ref('')
const success=ref('')
watch(()=>state.value.service?.endpoint, address=>{ if(!endpoint.value && address) endpoint.value=address })
async function connect() {
  success.value=''
  if(await props.ai.connect(endpoint.value,key.value)) {
    form.value?.close()
    key.value=''
    endpoint.value=state.value.service!.endpoint
    success.value='连接成功，已获取 '+state.value.service!.models.length+' 个模型'
  }
}
</script>
<template>
<section class="panel ai-panel">
  <header class="panel-head"><h2><Cable/>AI 服务</h2><button class="outline-button" @click="form?.showModal()">{{state.service?'编辑服务':'添加服务'}}</button></header><div class="provider-overview"><strong>{{state.service?'OpenAI 兼容服务':'尚未配置模型服务'}}</strong><p>{{state.service?.endpoint}}</p><span v-if="state.service" class="caption">{{state.service.models.length}} 个模型 · 当前使用 {{state.service.selectedModel}}</span><p v-if="success" role="status">{{success}}</p></div>
  <Teleport to="body"><dialog ref="form" class="global-search-sheet provider-dialog" aria-label="模型服务配置" @cancel="key=''"><div class="panel-head"><h2>{{state.service?'编辑服务':'添加服务'}}</h2><button aria-label="关闭" @click="form?.close();key=''">关闭</button></div>
  <form class="ai-form" @submit.prevent="connect">
    <label>服务根地址<input v-model="endpoint" type="url" required placeholder="https://api.openai.com/v1" :disabled="busy" @input="success=''"/></label>
    <label>API 密钥<input v-model="key" type="password" autocomplete="off" spellcheck="false" :disabled="busy" :placeholder="state.service?.hasKey && endpoint===state.service.endpoint?'留空沿用此地址的已保存密钥':'本机免鉴权服务可留空'" @input="success=''"/></label>
    <p class="caption">成功连接后，密钥存入 Windows 凭据管理器。</p>
    <div class="ai-actions"><button class="primary" :disabled="busy || !endpoint.trim()">{{ busy?'处理中…':'测试连接并保存' }}</button><span v-if="success" role="status" class="ai-success"><Check :size="15"/>{{ success }}</span></div>
    <p v-if="error" class="ai-failure" role="alert">{{ error }}</p>
  </form></dialog></Teleport>
</section>
<section v-if="state.service" class="panel ai-panel"><header class="panel-head"><h2>可用模型</h2><a href="#home/overview">前往工作台</a></header><div class="ai-list"><code v-for="model in state.service.models" :key="model">{{ model }}</code></div></section>
</template>
