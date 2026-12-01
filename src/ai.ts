import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

interface Service { endpoint: string; models: string[]; selectedModel: string; hasKey: boolean }
export interface Run {
  id: number; at: number; endpoint: string; model: string; instruction: string; input: string
  elapsedMs: number; error: string | null
  result: { summary?:string; architecture?:string; projectType?:string; runtimes?:string[]; languages: string[]; frameworks: string[]; evidence: string[]; uncertainties: string[] } | null
}
interface Workspace { service: Service | null; runs: Run[] }

export function useAi() {
  const state = ref<Workspace>({ service:null, runs:[] })
  const error = ref('')
  const busy = ref(false)
  const draft = ref('')
  const selectedId = ref<number>()
  const active = computed(()=>state.value.runs.find(run=>run.id===selectedId.value) ?? state.value.runs[0])
  async function refresh() { state.value = await invoke<Workspace>('ai_workspace') }
  async function perform(action:()=>Promise<void>) {
    if (busy.value) return false
    busy.value = true
    error.value = ''
    try { await action(); await refresh(); return true }
    catch (reason) { error.value = String(reason); return false }
    finally { busy.value = false }
  }
  return {
    state, error, busy, draft, selectedId, active,
    load: () => perform(async()=>{}),
    connect: (endpoint:string, apiKey:string) => perform(()=>invoke('connect_provider',{endpoint, apiKey})),
    choose: (model:string) => perform(()=>invoke('select_model',{endpoint:state.value.service?.endpoint, model})),
    analyze: (input:string) => perform(async()=>{ selectedId.value = await invoke<number>('run_analysis',{input}) })
  }
}
export type Ai = ReturnType<typeof useAi>

