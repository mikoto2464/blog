<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { blogAccount, blogRequest, type FriendLink } from '../api/blog'

const links = ref<FriendLink[]>([])
const loading = ref(false)
const loadError = ref('')
const error = ref('')
const notice = ref('')
const busy = ref(false)
const form = reactive({ title: '', url: '', description: '' })

async function load() {
  loading.value = true
  loadError.value = ''
  try { links.value = await blogRequest('/links') }
  catch (e) { loadError.value = (e as Error).message }
  finally { loading.value = false }
}
onMounted(load)
async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = notice.value = ''
  try {
    await blogRequest('/links', form)
    Object.assign(form, { title: '', url: '', description: '' })
    notice.value = '友链申请已提交，审核通过后会显示。'
  } catch (e) { error.value = (e as Error).message }
  finally { busy.value = false }
}
</script>

<template>
  <main class="container blog-community">
    <h1>友链</h1>
    <p v-if="loadError" class="form-error" role="alert">{{ loadError }} <button type="button" class="btn" @click="load">重试</button></p>
    <p v-else-if="loading">正在加载…</p>
    <p v-else-if="!links.length">还没有友链，欢迎申请。</p>
    <ul v-else class="blog-community-list stagger">
      <li v-for="(link, index) in links" :key="link.id" :style="{ '--i': index }" class="friend-link">
        <span class="friend-avatar" aria-hidden="true">{{ [...link.title.trim()][0]?.toUpperCase() ?? '·' }}</span>
        <a :href="link.url" target="_blank" rel="noopener noreferrer">{{ link.title }} ↗</a>
        <p v-if="link.description">{{ link.description }}</p>
      </li>
    </ul>
    <h2>申请友链</h2>
    <form v-if="blogAccount" class="blog-community-form" @submit.prevent="submit">
      <label>网站名称<input v-model="form.title" required maxlength="80" /></label>
      <label>网站地址<input v-model="form.url" type="url" required maxlength="2048" placeholder="https://example.com" /></label>
      <label>网站简介<textarea v-model="form.description" rows="3" maxlength="400" /></label>
      <button type="submit" :disabled="busy">提交申请</button>
    </form>
    <p v-else><RouterLink :to="{ name: 'login', query: { next: '/links' } }">登录后申请友链</RouterLink></p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <p v-if="error" class="form-error" role="alert">{{ error }}</p>
  </main>
</template>

<style scoped>
.friend-link{display:grid;grid-template-columns:auto 1fr;column-gap:14px;align-items:center}
.friend-link p{grid-column:2}
.friend-link a{font-weight:600}
.friend-link a::after{content:'';position:absolute;inset:0;border-radius:inherit}
.friend-avatar{grid-row:span 2;display:grid;place-items:center;width:44px;height:44px;border-radius:14px;background:var(--secondary-container);color:var(--on-secondary-container);font-weight:700;font-size:18px;transition:border-radius var(--motion-slow) var(--ease-spring)}
.friend-link:hover .friend-avatar{border-radius:50%}
</style>
