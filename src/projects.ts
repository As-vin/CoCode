import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { Run } from './ai'

export interface Project {id:number; name:string; root:string; architecture:string; runtimes:string[]; languages:string[]; frameworks:string[]; dependencies:number|null; scanned:number|null; profiled:boolean}
export interface Report {
  id:number; at:number; model:string|null; result:Run['result']; error:string|null
  files:{file:string;kind:string;dependencies:string[]}[]; warnings:string[]
}

export interface Preview extends Pick<Report,'result'|'files'|'warnings'|'error'> {token:string;name:string;root:string}
type Choice={kind:'existing';value:number}|{kind:'preview';value:Preview}
export function useProjects() {
  const preview=ref<Preview>()
  const list=ref<Project[]>([])
  const detailRequested=ref(false)
  const selectedId=ref<number>()
  const selected=computed(()=>list.value.find(project=>project.id===selectedId.value))
  const history=ref<Report[]>([])
  const busy=ref(false)
  const error=ref('')
  let revision=0
  async function load(){list.value=await invoke<Project[]>('project_list')}
  async function open(id:number){
    const ticket=++revision
    selectedId.value=id
    history.value=[]
    const reports=await invoke<Report[]>('project_history',{id})
    if(ticket===revision)history.value=reports
  }
  async function perform(action:()=>Promise<void>){
    if(busy.value)return false
    busy.value=true;error.value=''
    try{await action();return true}
    catch(reason){error.value=String(reason);return false}
    finally{busy.value=false}
  }
  return {preview,list,selected,detailRequested,history,busy,error,load,open,
    async importFolder(){let picked=false; await perform(async()=>{
      const choice=await invoke<Choice|null>('import_project')
      if(choice?.kind==='existing'){await load();await open(choice.value);picked=true}
      if(choice?.kind==='preview')preview.value=choice.value
    });return picked},
    async remove(id:number){return perform(async()=>{await invoke('remove_project',{id});selectedId.value=undefined;history.value=[];await load()})},
    async finish(confirm:boolean){return perform(async()=>{
      if(!preview.value)return
      const id=await invoke<number|null>('finish_import',{token:preview.value.token,confirm})
      preview.value=undefined
      if(id!==null){await load();await open(id)}
    })},
    async rescan(id:number){await perform(async()=>{await invoke('rescan_project',{id});await load();await open(id)})}
  }
}
export type Projects=ReturnType<typeof useProjects>

