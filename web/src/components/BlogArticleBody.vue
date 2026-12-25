<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from 'vue'

const props = defineProps<{ html: string }>()
const body = ref<HTMLElement | null>(null)

// Images that are still downloading fade in once decoded; cached ones show at once.
watch(() => props.html, () => nextTick(() => {
  for (const image of body.value?.querySelectorAll('img') ?? []) {
    if (image.complete) continue
    image.classList.add('img-pending')
    const reveal = () => image.classList.remove('img-pending')
    image.addEventListener('load', reveal, { once: true })
    image.addEventListener('error', reveal, { once: true })
  }
}), { immediate: true })
const notice = ref('')
let timer: ReturnType<typeof setTimeout> | undefined
let lastButton: HTMLButtonElement | undefined
let copySequence = 0

async function handleCodeAction(event: MouseEvent) {
  if (!(event.target instanceof HTMLButtonElement)) return
  const button = event.target
  const scroll = button.closest('.markdown-code-toolbar')?.nextElementSibling
  if (!(scroll instanceof HTMLElement) || !scroll.classList.contains('markdown-code-scroll')) return
  if (button.dataset.codeAction === 'wrap') {
    const wrap = scroll.classList.toggle('is-wrapped')
    button.setAttribute('aria-pressed', String(wrap))
    if (wrap) scroll.scrollLeft = 0
    return
  }
  if (button.dataset.codeAction !== 'copy') return
  const pre = scroll.querySelector(':scope > pre')
  if (!pre) return
  const sequence = ++copySequence
  clearTimeout(timer)
  if (lastButton) lastButton.textContent = '复制'
  notice.value = ''
  try {
    await navigator.clipboard.writeText(pre.textContent ?? '')
    if (sequence !== copySequence) return
    button.textContent = '已复制'
    notice.value = '代码已复制'
  } catch {
    if (sequence !== copySequence) return
    button.textContent = '复制失败'
    notice.value = '复制失败，请手动选中代码'
  }
  lastButton = button
  timer = setTimeout(() => {
    button.textContent = '复制'
    notice.value = ''
    lastButton = undefined
  }, 2200)
}

onBeforeUnmount(() => { ++copySequence; clearTimeout(timer) })
</script>

<template>
  <div ref="body" class="markdown-body" v-html="html" @click="handleCodeAction" />
  <span class="code-copy-notice" role="status">{{ notice }}</span>
</template>

<style scoped>
.code-copy-notice{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
</style>
