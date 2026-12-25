<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref } from 'vue'
import { preferences, setPreferences, theme, type Mode } from '../theme'
import UiIcon from './UiIcon.vue'

const open = ref(false)
const root = ref<HTMLElement | null>(null)
const trigger = ref<HTMLButtonElement | null>(null)
const modes: { value: Mode; label: string; icon: string }[] = [
  { value: 'dark', label: '深色', icon: 'moon' },
  { value: 'light', label: '浅色', icon: 'sun' },
  { value: 'system', label: '跟随系统', icon: 'auto' },
]

function onOutside(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) close(false)
}
function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') close(true)
}
async function toggle() {
  open.value = !open.value
  if (!open.value) return detach()
  document.addEventListener('pointerdown', onOutside)
  document.addEventListener('keydown', onKey)
  await nextTick()
  root.value?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus()
}
function detach() {
  document.removeEventListener('pointerdown', onOutside)
  document.removeEventListener('keydown', onKey)
}
function close(focus: boolean) {
  open.value = false
  detach()
  if (focus) trigger.value?.focus()
}
function choose(mode: Mode, event: MouseEvent) {
  if (mode === preferences.value.mode) return
  setPreferences({ mode }, event.detail ? { x: event.clientX, y: event.clientY } : undefined)
}
function toggleWallpaper(event: MouseEvent) {
  setPreferences({ wallpaper: !preferences.value.wallpaper }, event.detail ? { x: event.clientX, y: event.clientY } : undefined)
}
onBeforeUnmount(detach)
</script>

<template>
  <div ref="root" class="appearance">
    <button ref="trigger" type="button" class="appearance-trigger" aria-label="外观" title="外观" :aria-expanded="open" aria-haspopup="true" @click="toggle">
      <UiIcon name="palette" :size="20" />
    </button>
    <Transition name="menu">
      <div v-if="open" class="appearance-menu" role="group" aria-label="外观设置">
        <p class="appearance-label">主题</p>
        <div class="appearance-modes" role="radiogroup" aria-label="主题">
          <button v-for="mode in modes" :key="mode.value" type="button" role="radio" :aria-checked="preferences.mode === mode.value" @click="choose(mode.value, $event)">
            <UiIcon :name="mode.icon" :size="18" /><span>{{ mode.label }}</span>
          </button>
        </div>
        <button v-if="theme?.wallpaper" type="button" class="appearance-switch" role="switch" :aria-checked="preferences.wallpaper" @click="toggleWallpaper">
          <UiIcon name="image" :size="18" /><span>显示壁纸</span><i aria-hidden="true" />
        </button>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.appearance{position:relative}
.appearance-trigger{display:grid;place-items:center;width:40px;height:40px;border:0;border-radius:50%;background:transparent;color:var(--text-muted);cursor:pointer}
.appearance-trigger:hover,.appearance-trigger[aria-expanded=true]{background:color-mix(in srgb,var(--text) 9%,transparent);color:var(--text)}
.appearance-trigger[aria-expanded=true] .ui-icon{transform:rotate(-24deg)}
.appearance-menu{position:absolute;inset-inline-end:0;top:calc(100% + 8px);z-index:50;width:252px;padding:14px;border-radius:var(--shape-lg);background:color-mix(in srgb,var(--surface-soft) 92%,transparent);border:1px solid var(--pane-border);box-shadow:var(--elevation-3);backdrop-filter:blur(24px) saturate(1.3);-webkit-backdrop-filter:blur(24px) saturate(1.3);transform-origin:top right}
.appearance-label{margin:0 4px 8px;color:var(--text-muted);font-size:12px}
.appearance-modes{display:grid;grid-template-columns:repeat(3,1fr);gap:4px;padding:4px;border-radius:var(--shape-md);background:var(--surface-lowest)}
.appearance-modes button{display:grid;justify-items:center;gap:3px;padding:9px 2px;border:0;border-radius:11px;background:transparent;color:var(--text-muted);cursor:pointer;font-size:12px}
.appearance-modes button:hover{background:var(--surface-high);color:var(--text)}
.appearance-modes button[aria-checked=true]{background:var(--accent-container);color:var(--accent-dark)}
.appearance-switch{display:flex;align-items:center;gap:10px;width:100%;margin-top:10px;padding:10px 8px 10px 10px;border:0;border-radius:var(--shape-md);background:transparent;color:var(--text);cursor:pointer;font-size:13px;text-align:start}
.appearance-switch:hover{background:var(--surface-high)}
.appearance-switch span{flex:1}
.appearance-switch i{position:relative;width:40px;height:24px;border-radius:12px;border:2px solid var(--text-subtle);background:var(--surface-highest);transition:background-color var(--motion-fast),border-color var(--motion-fast)}
.appearance-switch i::after{content:'';position:absolute;top:50%;left:4px;width:12px;height:12px;border-radius:50%;background:var(--text-subtle);translate:0 -50%;transition:left var(--motion-standard) var(--ease-spring),width var(--motion-standard) var(--ease-spring),height var(--motion-standard) var(--ease-spring),background-color var(--motion-fast)}
.appearance-switch[aria-checked=true] i{background:var(--accent);border-color:var(--accent)}
.appearance-switch[aria-checked=true] i::after{left:18px;width:16px;height:16px;background:var(--on-accent)}
.menu-enter-active,.menu-leave-active{transition:opacity 160ms ease,transform 240ms var(--ease-emphasized)}
.menu-enter-from,.menu-leave-to{opacity:0;transform:translateY(-6px) scale(.94)}
</style>
