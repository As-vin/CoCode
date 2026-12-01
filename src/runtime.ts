import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface Session {id:number;project:number;name:string;status:string;started:number}
export interface Detail {steps:string;log:string;resources:string[];diagnosis:string}
export const labels:Record<string,string>={starting:'启动中',running:'运行中',stopping:'停止中',stopped:'已停止',failed:'失败',interrupted:'已中断'}
export function useRuntime(){
  const sessions=ref<Session[]>([]), selection=ref<number>(), error=ref(''), busy=ref(false)
  const running=computed(()=>sessions.value.filter(item=>item.status==='running'))
  const current=computed(()=>sessions.value.find(item=>item.id===selection.value))
  let timer:ReturnType<typeof setTimeout>,disposed=false,revision=0
  async function refresh(){
    const ticket=++revision
    const items=await invoke<Session[]>('runtime_list')
    if(ticket===revision)sessions.value=items
  }
  async function poll(){
    try{await refresh()}catch(reason){error.value=String(reason)}
    if(!disposed)timer=setTimeout(poll,1000)
  }
  function readSelection(){
    const match = /^#projects\/running\/(\d+)$/.exec(location.hash)
    selection.value = match ? Number(match[1]) : undefined
  }
  onMounted(()=>{
    readSelection()
    window.addEventListener('hashchange', readSelection)
    void poll()
  })
  onUnmounted(()=>{
    disposed=true
    clearTimeout(timer)
    window.removeEventListener('hashchange', readSelection)
  })
  async function launch(project:number){
    if(busy.value)return
    busy.value=true;error.value=''
    try{
      const active=sessions.value.find(item=>item.project===project && ['running','starting','stopping'].includes(item.status))
      const id=active?.id??await invoke<number>('start_project',{project})
      await refresh()
      location.hash='projects/running/'+id
    }catch(reason){error.value=String(reason)}finally{busy.value=false}
  }
  return {sessions,selection,error,busy,running,current,launch}
}
export type Runtime=ReturnType<typeof useRuntime>
