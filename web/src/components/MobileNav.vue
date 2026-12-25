<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'
import { blogAccount } from '../api/blog'
import UiIcon from './UiIcon.vue'

const emit = defineEmits<{ logout: [] }>()
defineProps<{ busy: boolean }>()
const route = useRoute()
const sheet = ref<HTMLDialogElement | null>(null)
const items = computed(() => [
  { to: '/', label: '文章', icon: 'overview' },
  { to: '/links', label: '友链', icon: 'globe' },
  { to: '/guestbook', label: '留言板', icon: 'task' },
])
const accountActive = computed(() => ['login', 'register', 'manage'].includes(String(route.name)))

function openSheet() { sheet.value?.showModal() }
function closeSheet() { sheet.value?.close() }
// Tapping the dimmed area outside the sheet closes it.
function onSheetClick(event: MouseEvent) {
  if (event.target === sheet.value) closeSheet()
}
function logout() { closeSheet(); emit('logout') }
</script>

<template>
  <nav class="bottom-nav" aria-label="博客导航">
    <RouterLink v-for="item in items" :key="item.to" :to="item.to" class="bottom-nav-item" data-no-ripple>
      <span class="bottom-nav-icon"><UiIcon :name="item.icon" :size="22" /></span>
      <span class="bottom-nav-label">{{ item.label }}</span>
    </RouterLink>
    <RouterLink v-if="!blogAccount" :to="{ name: 'login', query: { next: route.fullPath } }" class="bottom-nav-item" :class="{ 'router-link-exact-active': accountActive }" data-no-ripple>
      <span class="bottom-nav-icon"><UiIcon name="user" :size="22" /></span>
      <span class="bottom-nav-label">登录</span>
    </RouterLink>
    <button v-else type="button" class="bottom-nav-item" :class="{ 'router-link-exact-active': accountActive }" aria-haspopup="dialog" data-no-ripple @click="openSheet">
      <span class="bottom-nav-icon"><UiIcon name="user" :size="22" /></span>
      <span class="bottom-nav-label">我的</span>
    </button>
  </nav>
  <dialog ref="sheet" class="account-sheet" aria-labelledby="account-sheet-title" @click="onSheetClick">
    <div class="account-sheet-body">
      <span class="account-sheet-handle" aria-hidden="true" />
      <div class="account-sheet-head">
        <span class="account-avatar" aria-hidden="true">{{ [...(blogAccount?.username ?? '?')][0]?.toUpperCase() }}</span>
        <div>
          <h2 id="account-sheet-title">{{ blogAccount?.username }}</h2>
          <p>{{ blogAccount?.is_admin ? '博客管理员' : '读者' }}</p>
        </div>
      </div>
      <RouterLink v-if="blogAccount?.is_admin" to="/manage" class="account-sheet-row" @click="closeSheet"><UiIcon name="settings" :size="20" />博客管理<UiIcon name="chevron" :size="18" /></RouterLink>
      <button type="button" class="account-sheet-row danger" :disabled="busy" @click="logout"><UiIcon name="logout" :size="20" />退出登录</button>
    </div>
  </dialog>
</template>

<style scoped>
.bottom-nav{display:none}
@media (max-width:700px){
  .bottom-nav{position:fixed;inset:auto 0 0;z-index:40;display:grid;grid-template-columns:repeat(4,1fr);padding:8px 4px calc(10px + env(safe-area-inset-bottom));background:color-mix(in srgb,var(--surface-soft) 88%,transparent);border-top:1px solid var(--pane-border);backdrop-filter:blur(20px) saturate(1.3);-webkit-backdrop-filter:blur(20px) saturate(1.3);transition:translate 320ms var(--ease-emphasized)}
}
.bottom-nav-item{display:grid;justify-items:center;gap:4px;min-width:0;padding:0;border:0;background:none;color:var(--text-muted);font:inherit;font-size:12px;line-height:1.2;cursor:pointer;text-decoration:none}
.bottom-nav-item:hover{text-decoration:none;color:var(--text)}
.bottom-nav-icon{position:relative;display:grid;place-items:center;width:64px;height:32px;border-radius:16px}
.bottom-nav-icon::before{content:'';position:absolute;inset:0;border-radius:inherit;background:var(--secondary-container);opacity:0;scale:.4 1;transition:opacity 200ms ease,scale 400ms var(--ease-spring)}
.bottom-nav-icon .ui-icon{position:relative}
.bottom-nav-item.router-link-exact-active{color:var(--text);font-weight:600}
.bottom-nav-item.router-link-exact-active .bottom-nav-icon{color:var(--on-secondary-container)}
.bottom-nav-item.router-link-exact-active .bottom-nav-icon::before{opacity:1;scale:1}
.bottom-nav-item:active .bottom-nav-icon{background:color-mix(in srgb,var(--text) 10%,transparent)}
.bottom-nav-label{max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}

/* Bottom sheet */
.account-sheet{position:fixed;inset:auto 0 0;width:100%;max-width:560px;margin:0 auto;padding:0;border:0;border-radius:28px 28px 0 0;background:var(--surface-high);color:var(--text);box-shadow:var(--elevation-4);translate:0 0;scale:1}
.account-sheet[open]{animation:sheet-up 380ms var(--ease-decel)}
@keyframes sheet-up{from{translate:0 100%}to{translate:0 0}}
.account-sheet-body{display:grid;gap:6px;padding:10px 16px calc(20px + env(safe-area-inset-bottom))}
.account-sheet-handle{justify-self:center;width:32px;height:4px;margin-bottom:12px;border-radius:2px;background:var(--text-subtle);opacity:.5}
.account-sheet-head{display:flex;align-items:center;gap:14px;padding:4px 8px 14px;border-bottom:1px solid var(--border);margin-bottom:6px}
.account-sheet-head h2{margin:0;font-size:18px;overflow-wrap:anywhere}
.account-sheet-head p{margin:2px 0 0;font-size:13px;color:var(--text-muted)}
.account-avatar{display:grid;place-items:center;flex:none;width:48px;height:48px;border-radius:50%;background:var(--accent-container);color:var(--accent-dark);font-size:20px;font-weight:700}
.account-sheet-row{display:flex;align-items:center;gap:14px;min-height:56px;padding:0 12px;border:0;border-radius:var(--shape-md);background:transparent;color:var(--text);font:inherit;font-size:15px;text-align:start;cursor:pointer;text-decoration:none}
.account-sheet-row:hover{background:color-mix(in srgb,var(--text) 8%,transparent);text-decoration:none;color:var(--text)}
.account-sheet-row .ui-icon:last-child:not(:first-child){margin-inline-start:auto;color:var(--text-subtle)}
.account-sheet-row.danger{color:var(--danger)}
</style>
