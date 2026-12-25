<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { blogAccount, blogRequest } from '../api/blog'
import AppearanceMenu from '../components/AppearanceMenu.vue'
import MobileNav from '../components/MobileNav.vue'
import SiteBackdrop from '../components/SiteBackdrop.vue'
import TopProgress from '../components/TopProgress.vue'
import UiIcon from '../components/UiIcon.vue'

const sessionError = ref('')
const busy = ref(false)
const content = ref<HTMLElement | null>(null)
const scrolled = ref(false)
const route = useRoute()
const nav = ref<HTMLElement | null>(null)
const indicator = ref<{ x: number; y: number; w: number; h: number; on: boolean; instant: boolean }>({ x: 0, y: 0, w: 0, h: 0, on: false, instant: true })
// Slide a single pill to the active link instead of swapping backgrounds.
function placeIndicator(instant = false) {
  const active = nav.value?.querySelector<HTMLElement>('.router-link-exact-active')
  if (!active) { indicator.value = { ...indicator.value, on: false }; return }
  indicator.value = {
    x: active.offsetLeft, y: active.offsetTop, w: active.offsetWidth, h: active.offsetHeight,
    on: true, instant: instant || !indicator.value.on,
  }
}
watch(() => [route.fullPath, blogAccount.value], () => nextTick(() => placeIndicator()))
let navObserver: ResizeObserver | undefined
const showTop = ref(false)
function focusContent() {
  content.value?.focus()
}
let frame = 0
let lastY = 0
// On phones the top and bottom bars slide away while reading downwards and
// return as soon as the reader scrolls back up.
function onScroll() {
  if (frame) return
  frame = requestAnimationFrame(() => {
    frame = 0
    const y = window.scrollY
    scrolled.value = y > 8
    showTop.value = y > window.innerHeight * 1.2
    const delta = y - lastY
    if (Math.abs(delta) > 6 || y < 80) {
      document.documentElement.classList.toggle('bars-hidden', y >= 80 && delta > 0)
      lastY = y
    }
  })
}
watch(() => route.fullPath, () => document.documentElement.classList.remove('bars-hidden'))
function toTop() {
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  window.scrollTo({ top: 0, behavior: reduce ? 'auto' : 'smooth' })
}
onMounted(async () => {
  window.addEventListener('scroll', onScroll, { passive: true })
  navObserver = new ResizeObserver(() => placeIndicator(true))
  if (nav.value) navObserver.observe(nav.value, { box: 'border-box' })
  placeIndicator(true)
  void document.fonts?.ready.then(() => placeIndicator(true))
  onScroll()
  try { blogAccount.value = await blogRequest('/me') }
  catch { sessionError.value = '暂时无法读取登录状态，请刷新重试。' }
})
onBeforeUnmount(() => {
  window.removeEventListener('scroll', onScroll)
  navObserver?.disconnect()
  document.documentElement.classList.remove('bars-hidden')
})
async function logout() {
  busy.value = true
  sessionError.value = ''
  try { await blogRequest('/logout', {}); blogAccount.value = null }
  catch { sessionError.value = '退出失败，请重试。' }
  finally { busy.value = false }
}
</script>

<template>
  <SiteBackdrop />
  <TopProgress />
  <a class="blog-skip" href="#blog-content" @click.prevent="focusContent">跳到正文</a>
  <header class="blog-community-nav" :class="{ scrolled }">
    <RouterLink class="blog-brand" to="/">
      <span class="blog-brand-mark" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M5 18c6-1 11-5 14-12-7 0-12 3-13 8m-1 4 8-8M4 21h16"/></svg></span>
      <span>h1kari</span>
    </RouterLink>
    <nav ref="nav" aria-label="博客导航" class="has-indicator">
      <span class="nav-indicator" :class="{ instant: indicator.instant }" aria-hidden="true" :style="{ translate: `${indicator.x}px ${indicator.y}px`, width: `${indicator.w}px`, height: `${indicator.h}px`, opacity: indicator.on ? 1 : 0 }" />
      <RouterLink to="/">文章</RouterLink>
      <RouterLink to="/links">友链</RouterLink>
      <RouterLink to="/guestbook">留言板</RouterLink>
      <template v-if="blogAccount">
        <RouterLink v-if="blogAccount.is_admin" to="/manage">管理</RouterLink>
        <span class="blog-session-name">{{ blogAccount.username }}</span>
        <button type="button" class="btn" :disabled="busy" @click="logout">退出</button>
      </template>
      <template v-else>
        <RouterLink :to="{ name: 'login', query: { next: $route.fullPath } }">登录</RouterLink>
        <RouterLink :to="{ name: 'register', query: { next: $route.fullPath } }">注册</RouterLink>
      </template>
      <AppearanceMenu />
    </nav>
    <AppearanceMenu class="mobile-only" />
  </header>
  <p v-if="sessionError" class="container form-error" role="alert">{{ sessionError }}</p>
  <div id="blog-content" ref="content" tabindex="-1">
    <RouterView v-slot="{ Component, route }">
      <Transition name="route" mode="out-in">
        <component :is="Component" :key="route.name === 'login' || route.name === 'register' ? 'auth' : route.path" />
      </Transition>
    </RouterView>
  </div>
  <footer class="blog-footer"><span>© 2026 h1kari</span><span>闽ICP备2026035045号-1</span></footer>
  <MobileNav :busy="busy" @logout="logout" />
  <Transition name="fab">
    <button v-if="showTop" type="button" class="to-top" aria-label="回到顶部" title="回到顶部" @click="toTop"><UiIcon name="up" :size="22" /></button>
  </Transition>
</template>

<style scoped>
.to-top{position:fixed;inset-inline-end:clamp(16px,3vw,32px);bottom:clamp(16px,3vw,32px);z-index:30;display:grid;place-items:center;width:56px;height:56px;border:0;border-radius:18px;background:var(--accent-container);color:var(--accent-dark);box-shadow:var(--elevation-3);cursor:pointer}
.to-top:hover{box-shadow:var(--elevation-4);background:color-mix(in srgb,var(--accent-container) 88%,var(--accent-dark))}
.fab-enter-active,.fab-leave-active{transition:opacity 200ms ease,scale 320ms var(--ease-spring),translate 320ms var(--ease-emphasized)}
.fab-enter-from,.fab-leave-to{opacity:0;scale:.6;translate:0 12px}
@media(max-width:700px){
  .to-top{width:48px;height:48px;border-radius:16px;bottom:calc(92px + env(safe-area-inset-bottom));transition:bottom 320ms var(--ease-emphasized),box-shadow 220ms ease,opacity 200ms ease,scale 320ms var(--ease-spring),translate 320ms var(--ease-emphasized)}
}
</style>
