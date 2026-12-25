<script setup lang="ts">
import { ref, watch } from 'vue'
import { blogAccount, blogRequest } from '../api/blog'
import ThemeStudio from '../components/ThemeStudio.vue'
import UiIcon from '../components/UiIcon.vue'

type Submission<T> = { id: number; author: string; created_at: number; details: T }
type Queue = {
  links: Submission<{ title: string; url: string; description: string }>[]
  comments: Submission<{ article: string; body: string }>[]
}
type Articles = {
  post_count: number; checked_at: number | null; downloaded_posts: number
  next_auto_sync_at: number
  last_auto_sync: { finished_at: number; succeeded: boolean } | null
}

const queue = ref<Queue | null>(null)
const articles = ref<Articles | null>(null)
const error = ref('')
const notice = ref('')
const busy = ref<'refresh' | 'sync' | 'review' | null>(null)
const dateFormat = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', dateStyle: 'medium', timeStyle: 'short', hourCycle: 'h23' })
const dateLabel = (seconds: number | null | undefined) => seconds ? dateFormat.format(seconds * 1000) : '—'

async function run(kind: NonNullable<typeof busy.value>, action: () => Promise<void>) {
  if (busy.value || !blogAccount.value?.is_admin) return
  busy.value = kind
  error.value = ''
  notice.value = ''
  try { await action() }
  catch (e) { error.value = (e as Error).message }
  finally { busy.value = null }
}

function refresh() {
  return run('refresh', async () => {
    const [pending, status] = await Promise.all([
      blogRequest<Queue>('/manage/pending'),
      blogRequest<Articles>('/manage/articles'),
    ])
    queue.value = pending
    articles.value = status
  })
}

watch(blogAccount, account => {
  if (account?.is_admin) void refresh()
  else { queue.value = null; articles.value = null }
}, { immediate: true })

function moderate(content: 'link' | 'comment', id: number, approved: boolean) {
  return run('review', async () => {
    await blogRequest('/manage/moderate', { content, id, approved })
    queue.value = await blogRequest<Queue>('/manage/pending')
    notice.value = approved ? '已通过审核。' : '已拒绝。'
  })
}

function sync() {
  return run('sync', async () => {
    const status = await blogRequest<Articles>('/manage/articles', {})
    articles.value = status
    notice.value = status.downloaded_posts ? `文章已同步，本次拉取 ${status.downloaded_posts} 篇。` : '同步完成，本次没有新下载。'
  })
}
</script>

<template>
  <main class="container manage">
    <header class="manage-header">
      <h1>博客管理</h1>
      <button v-if="blogAccount?.is_admin" type="button" class="manage-button" :disabled="!!busy" @click="refresh"><UiIcon name="refresh" :size="17" />{{ busy === 'refresh' ? '刷新中…' : '刷新' }}</button>
    </header>
    <p v-if="!blogAccount" class="manage-card manage-access"><RouterLink to="/login?next=/manage">请登录博客管理员账号</RouterLink></p>
    <p v-else-if="!blogAccount.is_admin" class="manage-card manage-access">仅博客管理员可操作。</p>
    <template v-else>
      <p v-if="error" class="manage-message is-error" role="alert"><UiIcon name="alert" :size="18" />{{ error }}</p>
      <p v-if="notice" class="manage-message" role="status"><UiIcon name="check" :size="18" />{{ notice }}</p>
      <section class="manage-card sync-card" aria-labelledby="manage-sync-title" :aria-busy="busy === 'sync' || busy === 'refresh'">
        <header class="manage-card-header">
          <span class="manage-icon"><UiIcon name="refresh" :size="20" /></span>
          <div><h2 id="manage-sync-title">文章同步</h2><p>每天 03:00 自动拉取 · 北京时间</p></div>
          <button type="button" class="manage-button primary" :disabled="!!busy" @click="sync">{{ busy === 'sync' ? '同步中…' : '立即同步' }}</button>
        </header>
        <dl class="sync-details">
          <div class="sync-volume"><dt>已发布文章</dt><dd>{{ articles?.post_count ?? '—' }}<small v-if="articles"> 篇</small></dd></div>
          <div><dt>上次成功检查</dt><dd>{{ dateLabel(articles?.checked_at) }}</dd></div>
          <div><dt>下次自动同步</dt><dd>{{ dateLabel(articles?.next_auto_sync_at) }}</dd></div>
          <div><dt>最近自动同步</dt><dd v-if="articles?.last_auto_sync"><span :class="articles.last_auto_sync.succeeded ? 'sync-success' : 'sync-error'">{{ articles.last_auto_sync.succeeded ? '成功' : '失败' }}</span> · {{ dateLabel(articles.last_auto_sync.finished_at) }}</dd><dd v-else>尚无记录</dd></div>
        </dl>
      </section>
      <ThemeStudio />
      <div v-if="queue" class="review-grid">
        <section class="manage-card review-card" aria-labelledby="manage-links-title">
          <header class="manage-card-header"><span class="manage-icon"><UiIcon name="routes" :size="20" /></span><h2 id="manage-links-title">待审核友链</h2><span class="review-count">{{ queue.links.length }}</span></header>
          <p v-if="!queue.links.length" class="review-empty">暂无申请</p>
          <article v-for="item in queue.links" :key="item.id" class="blog-review">
            <h3>{{ item.details.title }}</h3>
            <p class="review-meta">{{ item.author }} · {{ dateLabel(item.created_at) }}</p>
            <a :href="item.details.url" target="_blank" rel="noopener noreferrer">{{ item.details.url }} ↗</a>
            <p v-if="item.details.description">{{ item.details.description }}</p>
            <div class="review-actions"><button type="button" class="manage-button" :disabled="!!busy" @click="moderate('link', item.id, false)">拒绝</button><button type="button" class="manage-button tonal" :disabled="!!busy" @click="moderate('link', item.id, true)">通过</button></div>
          </article>
        </section>
        <section class="manage-card review-card" aria-labelledby="manage-comments-title">
          <header class="manage-card-header"><span class="manage-icon"><UiIcon name="task" :size="20" /></span><h2 id="manage-comments-title">待审核评论</h2><span class="review-count">{{ queue.comments.length }}</span></header>
          <p v-if="!queue.comments.length" class="review-empty">暂无评论</p>
          <article v-for="item in queue.comments" :key="item.id" class="blog-review">
            <h3>{{ item.author }}</h3>
            <p class="review-meta">{{ dateLabel(item.created_at) }}</p>
            <RouterLink :to="{ path: '/', query: { post: item.details.article } }">查看原文章 ↗</RouterLink>
            <p>{{ item.details.body }}</p>
            <div class="review-actions"><button type="button" class="manage-button" :disabled="!!busy" @click="moderate('comment', item.id, false)">拒绝</button><button type="button" class="manage-button tonal" :disabled="!!busy" @click="moderate('comment', item.id, true)">通过</button></div>
          </article>
        </section>
      </div>
    </template>
  </main>
</template>

<style>
.manage{max-width:var(--blog-width);padding-top:38px;display:grid;gap:24px}
.manage-header,.manage-card-header{display:flex;flex-wrap:wrap;align-items:center;gap:12px}
.manage-header{justify-content:space-between;margin-bottom:2px;padding:0 4px 12px}
.manage h1,.manage h2,.manage h3,.manage p{margin:0}
.manage h1{font-size:clamp(35px,5vw,57px);font-weight:630;line-height:1.15;letter-spacing:-.04em}
.manage h2{font-size:clamp(19px,3vw,23px);line-height:1.35;font-weight:630}
.manage h3{font-size:15px;line-height:1.45}
.manage-card{min-width:0;border-radius:var(--shape-xl);background:var(--pane);border:1px solid var(--pane-border);backdrop-filter:var(--glass-filter);-webkit-backdrop-filter:var(--glass-filter);padding:clamp(18px,4vw,34px);animation:surface-arrive .5s var(--ease-decel) both}
.manage>.manage-card:nth-of-type(2){animation-delay:.06s}
.review-grid .manage-card:nth-child(2){animation-delay:.12s}
.manage-access{max-width:32rem}
.manage-icon{flex:none;display:grid;place-items:center;width:49px;height:49px;border-radius:18px;background:var(--surface-high);color:var(--accent)}
.sync-card{background:var(--pane-tonal)}
.sync-card .manage-icon{background:var(--accent-container);color:var(--accent-dark)}
.manage-card-header p{font-size:12px;color:var(--text-muted);margin-top:4px}
.sync-card .primary,.review-count{margin-inline-start:auto}
.manage-button{display:inline-flex;gap:7px;align-items:center;justify-content:center;min-height:40px;padding:5px 15px;border:1px solid var(--border);border-radius:24px;background:transparent;color:var(--text);cursor:pointer;font-size:13px}
.manage-button:hover:not(:disabled){background:var(--surface-high)}
.manage-button.primary{background:var(--accent);color:var(--on-accent);border-color:transparent;font-weight:650}
.manage-button.primary:hover:not(:disabled){background:color-mix(in srgb,var(--accent) 88%,var(--on-accent));box-shadow:var(--elevation-1)}
.manage-button.tonal{background:var(--accent-container);color:var(--accent-dark);border-color:transparent}
.manage-button:disabled{cursor:wait}
.sync-details{margin:24px 0 0;display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:4px}
.sync-details>div{display:flex;flex-direction:column;justify-content:space-between;background:var(--pane);border-radius:7px;padding:14px 16px}
.sync-details>div:first-child{border-start-start-radius:20px;border-end-start-radius:20px}
.sync-details>div:last-child{border-start-end-radius:20px;border-end-end-radius:20px}
.sync-details dt,.review-meta,.review-empty{color:var(--text-muted);font-size:12px}
.sync-details dd{margin:3px 0 0;font-size:14px;font-weight:600;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}
.sync-details .sync-volume dd{font-size:clamp(24px,4vw,38px);line-height:1.1;color:var(--accent-dark)}
.sync-volume small{font-size:13px;color:var(--text-muted)}
.sync-success{color:var(--success)}
.sync-error,.manage-message.is-error{color:var(--danger)}
.review-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:24px;align-items:start}
.review-count{min-width:27px;padding:2px 8px;border-radius:20px;text-align:center;font-size:12px;background:var(--surface-high);color:var(--text-muted)}
.manage .review-empty{margin:18px 0 0;padding:18px;border-top:1px solid var(--border);text-align:center}
.blog-review{display:grid;gap:6px;margin-top:12px;padding:14px;border-radius:16px;background:var(--pane-soft);overflow-wrap:anywhere;font-size:14px}
.blog-review p{white-space:pre-wrap}
.review-actions{display:flex;justify-content:flex-end;gap:7px;margin-top:4px}
.manage-message{display:flex;align-items:center;gap:8px;padding:10px 14px;border-radius:14px;background:var(--surface-high);color:var(--success)}
@media(max-width:760px){
  .sync-details{grid-template-columns:repeat(2,minmax(0,1fr))}
  .sync-details>div{padding:12px;min-height:74px}
  .sync-details>div:first-child{border-end-start-radius:7px}
  .sync-details>div:nth-child(2){border-start-end-radius:20px}
  .sync-details>div:nth-child(3){border-end-start-radius:20px}
  .sync-details>div:last-child{border-start-end-radius:7px}
  .review-grid{grid-template-columns:minmax(0,1fr)}
}
@media(max-width:430px){.manage{padding-top:24px}.sync-card .primary{margin-inline-start:0}.manage-card-header{gap:9px}}
</style>
