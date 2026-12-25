<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { blogAccount, blogRequest, returnToBlog } from '../api/blog'

const route = useRoute()
const router = useRouter()
const register = computed(() => route.name === 'register')
const username = ref('')
const password = ref('')
const confirmation = ref('')
const busy = ref(false)
const error = ref('')
watch(register, () => { password.value = ''; confirmation.value = ''; error.value = '' })

async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  const credentials = { username: username.value.trim(), password: password.value }
  const next = returnToBlog(route.query.next)
  try {
    if (register.value) {
      await blogRequest('/register', { ...credentials, confirm_password: confirmation.value })
      await router.replace({ name: 'login', query: { next, registered: '1' } })
    } else {
      blogAccount.value = await blogRequest('/login', credentials)
      await router.replace(next)
    }
  } catch (e) { error.value = (e as Error).message }
  finally { busy.value = false }
}
</script>

<template>
  <main class="container blog-community narrow">
    <h1>{{ register ? '注册博客账号' : '登录博客' }}</h1>
    <p>博客账号仅用于发表评论和申请友链。</p>
    <p v-if="!register && route.query.registered === '1'" role="status">注册成功，请登录。</p>
    <form class="blog-community-form" @submit.prevent="submit">
      <label>用户名<input v-model="username" autocomplete="username" required minlength="3" maxlength="32" pattern="[A-Za-z0-9_]+" /></label>
      <label>密码<input v-model="password" type="password" required minlength="8" maxlength="72" :autocomplete="register ? 'new-password' : 'current-password'" /></label>
      <label v-if="register">确认密码<input v-model="confirmation" type="password" autocomplete="new-password" required maxlength="72" /></label>
      <p v-if="error" class="form-error" role="alert">{{ error }}</p>
      <button type="submit" :disabled="busy">{{ register ? '注册' : '登录' }}</button>
    </form>
    <RouterLink :to="{ name: register ? 'login' : 'register', query: { next: route.query.next } }">
      {{ register ? '已有账号？登录' : '没有账号？注册' }}
    </RouterLink>
  </main>
</template>
