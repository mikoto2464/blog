<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { blogAccount, blogRequest, type Comment } from '../api/blog'

const props = defineProps<{ slug: string }>()
const path = computed(() => '/posts/' + encodeURIComponent(props.slug) + '/comments')
const comments = ref<Comment[]>([])
const more = ref(false)
const loading = ref(false)
const ready = ref(false)
const busy = ref(false)
const loadError = ref('')
const error = ref('')
const notice = ref('')
const body = ref('')
async function load(older = false) {
  if (loading.value) return
  loading.value = true
  loadError.value = ''
  try {
    const before = older ? comments.value.at(-1)?.id : undefined
    const items = await blogRequest<Comment[]>(path.value + (before ? '?before=' + before : ''))
    comments.value = older ? [...comments.value, ...items] : items
    more.value = items.length === 100
    ready.value = true
  } catch (e) { loadError.value = (e as Error).message }
  finally { loading.value = false }
}
onMounted(() => load())
async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = notice.value = ''
  try {
    await blogRequest(path.value, { body: body.value })
    body.value = ''
    notice.value = '评论已提交，审核通过后会显示。'
  } catch (e) { error.value = (e as Error).message }
  finally { busy.value = false }
}
</script>

<template>
  <section class="blog-community comments" aria-label="文章评论">
    <h2>评论</h2>
    <p v-if="loadError" class="form-error" role="alert">{{ loadError }} <button type="button" class="btn" @click="load(ready)">重试</button></p>
    <p v-if="ready && !comments.length">还没有评论。</p>
    <ul v-if="comments.length" class="blog-community-list stagger">
      <li v-for="(comment, index) in comments" :key="comment.id" :style="{ '--i': index % 20 }">
        <strong>{{ comment.username }}</strong>
        <time :datetime="new Date(comment.created_at * 1000).toISOString()">{{ new Date(comment.created_at * 1000).toLocaleDateString() }}</time>
        <p>{{ comment.body }}</p>
      </li>
    </ul>
    <button v-if="more && !loadError" type="button" class="btn" :disabled="loading" @click="load(true)">加载更早的评论</button>
    <form v-if="blogAccount" class="blog-community-form" @submit.prevent="submit">
      <label>发表评论<textarea v-model="body" rows="4" maxlength="2000" required /></label>
      <button type="submit" :disabled="busy">提交评论</button>
    </form>
    <p v-else><RouterLink :to="{ name: 'login', query: { next: $route.fullPath } }">登录后发表评论</RouterLink></p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <p v-if="error" role="alert" class="form-error">{{ error }}</p>
  </section>
</template>
