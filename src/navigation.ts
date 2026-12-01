import { ref, onMounted, onUnmounted, computed } from 'vue'
import { LayoutDashboard, FolderKanban, Boxes, Layers3, PencilRuler, Bot, Compass, Settings2, Activity, FolderOpen, Monitor, Palette, Database, Info, Play, DraftingCompass } from 'lucide-vue-next'

export const modules = [
  { id: 'home', label: '工作台', icon: LayoutDashboard, pages: [['overview', '工作台', LayoutDashboard], ['activity', '工作动态', Activity]] },
  { id: 'projects', label: '项目', icon: FolderKanban, pages: [['all', '所有项目', FolderOpen], ['running', '运行中', Play]] },
  { id: 'environment', label: '环境', icon: Boxes, pages: [['overview', '环境总览', Monitor]] },
  { id: 'assets', label: '素材库', icon: Layers3, pages: [['library', '资源库', Layers3]] },
  { id: 'studio', label: '设计工坊', icon: PencilRuler, pages: [['designs', '设计中', DraftingCompass]] },
  { id: 'ai', label: 'AI 服务', icon: Bot, pages: [['providers', '厂商配置', Bot]] },
  { id: 'discover', label: '发现', icon: Compass, pages: [['resources', '资源网站', Compass]] },
  { id: 'settings', label: '设置', icon: Settings2, pages: [['appearance', '外观', Palette], ['storage', '本地存储', Database], ['about', '关于', Info]] },
] as const

function resolveRoute() {
  const [section, page] = location.hash.slice(1).split('/')
  const module = modules.find(item => item.id === section) ?? modules[0]
  return { module, page: module.pages.find(item => item[0] === page) ?? module.pages[0] }
}

export function useNavigation() {
  const current = ref(resolveRoute())
  const sync = () => { current.value = resolveRoute() }
  onMounted(() => window.addEventListener('hashchange', sync))
  onUnmounted(() => window.removeEventListener('hashchange', sync))
  const module = computed(() => current.value.module)
  const page = computed(() => current.value.page)
  return { module, page }
}

