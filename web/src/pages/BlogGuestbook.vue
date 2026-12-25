<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { blogAccount, blogRequest } from '../api/blog'
import UiIcon from '../components/UiIcon.vue'

type Entry = { id: number; body: string; created_at: number }
type Page = { entries: Entry[]; next_before: number | null }
const entries = ref<Entry[]>([])
const before = ref<number | null>(null)
const loaded = ref(false)
const loading = ref(false)
const loadError = ref('')
const draft = ref('')
const size = computed(() => [...draft.value.trim()].length)
const sending = ref(false)
const submitError = ref('')
const notice = ref('')
const writeButton = ref<HTMLButtonElement | null>(null)
const composer = ref<HTMLDialogElement | null>(null)
const confirmDelete = ref<HTMLDialogElement | null>(null)
const selected = ref<Entry | null>(null)
const deleting = ref(false)
const deleteError = ref('')
const removed = new Set<number>()
const dates = new Intl.DateTimeFormat('zh-CN', { dateStyle: 'medium', timeStyle: 'short', hourCycle: 'h23', timeZone: 'Asia/Shanghai' })

function merge(incoming: Entry[]) {
  const byId = new Map(entries.value.map(entry => [entry.id, entry]))
  for (const entry of incoming) if (!removed.has(entry.id)) byId.set(entry.id, entry)
  entries.value = [...byId.values()].sort((a, b) => b.id - a.id)
}

async function load() {
  if (loading.value || (loaded.value && before.value === null)) return
  loading.value = true
  loadError.value = ''
  try {
    const query = before.value === null ? '' : `?before=${before.value}`
    const page = await blogRequest<Page>('/guestbook' + query, undefined, 'omit')
    merge(page.entries)
    before.value = page.next_before
    loaded.value = true
  } catch (e) { loadError.value = (e as Error).message }
  finally { loading.value = false }
}

async function send() {
  if (sending.value || !size.value || size.value > 1000) return
  sending.value = true
  submitError.value = ''
  notice.value = ''
  try {
    const entry = await blogRequest<Entry>('/guestbook', { body: draft.value.trim() }, 'omit')
    merge([entry])
    draft.value = ''
    composer.value?.close()
    notice.value = '留言已发布。'
  } catch (e) { submitError.value = (e as Error).message }
  finally { sending.value = false }
}

function write() {
  submitError.value = ''
  notice.value = ''
  composer.value?.showModal()
}

function askDelete(entry: Entry) {
  if (!blogAccount.value?.is_admin) return
  selected.value = entry
  deleteError.value = ''
  notice.value = ''
  confirmDelete.value?.showModal()
}

async function remove() {
  const entry = selected.value
  if (!blogAccount.value?.is_admin || !entry || deleting.value) return
  deleting.value = true
  try {
    await blogRequest(`/manage/guestbook/${entry.id}/delete`, {})
    removed.add(entry.id)
    entries.value = entries.value.filter(item => item.id !== entry.id)
    confirmDelete.value?.close()
    notice.value = '留言已删除。'
    await nextTick()
    writeButton.value?.focus()
  } catch (e) { deleteError.value = (e as Error).message }
  finally { deleting.value = false }
}

onMounted(load)
</script>

<template>
  <main class="container guestbook">
    <header class="guestbook-heading"><h1>留言板</h1><button ref="writeButton" type="button" class="guestbook-write" @click="write"><UiIcon name="add" :size="19" />写留言</button></header>
    <p v-if="notice" class="guestbook-notice" role="status">{{ notice }}</p>
    <section class="guestbook-feed" aria-label="公开留言" :aria-busy="loading">
      <p v-if="loading && !loaded && !entries.length" role="status">正在加载留言…</p>
      <p v-else-if="loaded && !entries.length" class="guestbook-empty">还没有留言</p>
      <TransitionGroup v-if="entries.length" tag="ol" name="entry" class="guestbook-entries stagger">
        <li v-for="(entry,index) in entries" :key="entry.id" :style="{'--i':index%20}">
          <header>
            <span class="guestbook-avatar"><UiIcon name="user" :size="19" /></span>
            <div class="guestbook-byline"><strong>匿名访客</strong><time :datetime="new Date(entry.created_at * 1000).toISOString()">{{ dates.format(entry.created_at * 1000) }}</time></div>
            <button v-if="blogAccount?.is_admin" type="button" class="guestbook-delete" aria-label="删除留言" title="删除留言" @click="askDelete(entry)"><UiIcon name="delete" :size="18" /></button>
          </header>
          <p>{{ entry.body }}</p>
        </li>
      </TransitionGroup>
      <p v-if="loadError" class="form-error" role="alert">{{ loadError }}</p>
      <button v-if="loadError || before !== null" type="button" class="btn" :disabled="loading" @click="load">{{ loading ? '加载中…' : loadError ? '重试' : '加载更多' }}</button>
    </section>
    <dialog ref="composer" class="guestbook-dialog" aria-labelledby="guestbook-compose-title" @cancel="sending && $event.preventDefault()">
      <form class="guestbook-form" :aria-busy="sending" @submit.prevent="send">
        <h2 id="guestbook-compose-title">写留言</h2>
        <textarea v-model="draft" aria-label="留言内容" aria-describedby="guestbook-count" :aria-invalid="size > 1000 || undefined" rows="5" maxlength="2000" required autofocus :readonly="sending" />
        <p v-if="submitError" class="form-error" role="alert">{{ submitError }}</p>
        <div class="guestbook-actions">
          <small id="guestbook-count" :class="{ 'form-error': size > 1000 }">{{ size }} / 1000</small>
          <button type="button" class="btn" :disabled="sending" @click="composer?.close()">取消</button>
          <button type="submit" :disabled="sending || !size || size > 1000">{{ sending ? '发布中…' : '发布' }}</button>
        </div>
      </form>
    </dialog>
    <dialog ref="confirmDelete" class="guestbook-dialog" aria-labelledby="guestbook-delete-title" @cancel="deleting && $event.preventDefault()">
      <div class="guestbook-form" :aria-busy="deleting">
        <h2 id="guestbook-delete-title">删除这条留言？</h2>
        <blockquote v-if="selected" class="guestbook-preview">{{ selected.body }}</blockquote>
        <p v-if="deleteError" class="form-error" role="alert">{{ deleteError }}</p>
        <div class="guestbook-actions">
          <button type="button" class="btn" autofocus :disabled="deleting" @click="confirmDelete?.close()">取消</button>
          <button type="button" class="guestbook-danger" :disabled="deleting || !blogAccount?.is_admin" @click="remove">{{ deleting ? '删除中…' : '删除' }}</button>
        </div>
      </div>
    </dialog>
  </main>
</template>

<style scoped>
.guestbook{max-width:840px;padding-top:38px}
.guestbook-heading{display:flex;align-items:center;justify-content:space-between;gap:14px;margin-bottom:24px}
.guestbook h1{margin:0;font-size:clamp(34px,5vw,52px);line-height:1.12;font-weight:550;letter-spacing:-.04em}
.guestbook-write{display:inline-flex;align-items:center;gap:8px;flex:none;min-height:56px;padding:0 20px 0 16px;border:0;border-radius:18px;background:var(--accent-container);color:var(--accent-dark);cursor:pointer;font-size:14px;font-weight:600;box-shadow:var(--elevation-2)}
.guestbook-write:hover{box-shadow:var(--elevation-3);background:color-mix(in srgb,var(--accent-container) 88%,var(--accent-dark))}
.guestbook-write:hover .ui-icon{transform:rotate(90deg)}
.guestbook-notice{margin:0 0 12px;color:var(--success);font-size:14px}
.guestbook-feed{display:grid;justify-items:start;gap:14px}
.guestbook-feed>p,.guestbook-form p{margin:0}
.guestbook-empty{width:100%;padding:42px 18px;text-align:center;color:var(--text-muted);font-size:14px;border-radius:var(--shape-lg);background:var(--pane);border:1px dashed var(--border)}
.guestbook-entries{position:relative;display:grid;gap:8px;list-style:none;width:100%;padding:0;margin:0}
.guestbook-entries li{min-width:0;padding:clamp(16px,4vw,26px);border-radius:var(--shape-lg);background:var(--pane);border:1px solid var(--pane-border);backdrop-filter:var(--glass-filter);-webkit-backdrop-filter:var(--glass-filter);transition:box-shadow var(--motion-standard),border-color var(--motion-standard)}
.guestbook-entries li:hover{box-shadow:var(--elevation-1);border-color:color-mix(in srgb,var(--accent) 30%,var(--pane-border))}
.entry-move{transition:transform .42s var(--ease-emphasized)}
.entry-enter-active{animation:surface-arrive .46s var(--ease-decel) both}
.entry-leave-active{position:absolute;inset-inline:0;transition:opacity .22s ease,scale .3s var(--ease-accel)}
.entry-leave-to{opacity:0;scale:.96}
.guestbook-entries header{display:flex;align-items:center;gap:10px;margin-bottom:12px}
.guestbook-avatar{display:grid;place-items:center;flex:none;width:38px;height:38px;border-radius:50%;background:var(--secondary-container);color:var(--on-secondary-container)}
.guestbook-byline{display:grid;gap:2px;line-height:1.35}
.guestbook-byline strong{font-size:13px;font-weight:600}
.guestbook-byline time{color:var(--text-muted);font-size:12px;font-variant-numeric:tabular-nums}
.guestbook-entries p{margin:0;color:var(--text);font-size:16px;line-height:1.8;white-space:pre-wrap;overflow-wrap:anywhere}
.guestbook-delete{display:grid;place-items:center;min-width:44px;min-height:44px;margin-inline-start:auto;border:0;border-radius:50%;background:transparent;color:var(--text-muted);cursor:pointer}
.guestbook-delete:hover{background:var(--surface-high);color:var(--danger)}
.guestbook-dialog{width:min(540px,calc(100% - 36px));max-height:calc(100dvh - 36px);padding:0;border:1px solid var(--pane-border);border-radius:var(--shape-xl);color:var(--text);background:var(--surface-high);box-shadow:var(--elevation-4)}
.guestbook-form{display:grid;gap:14px;padding:clamp(18px,5vw,28px)}
.guestbook-form h2{margin:0;font-size:22px;font-weight:600}
.guestbook-form textarea{width:100%;min-height:136px;resize:vertical;border-radius:14px;background:var(--surface-lowest)}
.guestbook-actions{display:flex;align-items:center;justify-content:flex-end;gap:8px}
.guestbook-actions small{margin-inline-end:auto}
.guestbook-actions small:not(.form-error){color:var(--text-muted)}
.guestbook-actions button{min-height:42px;padding-inline:15px}
.guestbook-preview{max-height:180px;overflow:auto;margin:0;padding:10px 14px;border-inline-start:2px solid var(--border);color:var(--text-muted);white-space:pre-wrap;overflow-wrap:anywhere}
.guestbook-danger{border:0;border-radius:24px;background:var(--danger);color:var(--on-danger);font-weight:600;cursor:pointer}
@media(max-width:600px){.guestbook{padding-top:26px}.guestbook-heading{margin-bottom:18px}}
</style>
