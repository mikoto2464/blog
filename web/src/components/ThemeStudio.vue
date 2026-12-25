<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { blogRequest } from '../api/blog'
import { applyTheme, DEFAULT_EFFECTS, resolvedMode, setPreview, theme, transition, type Effects, type Palettes, type SiteTheme } from '../theme'
import type { Extraction, SchemeName } from '../theme/extract'
import UiIcon from './UiIcon.vue'

const DEFAULT_SEED = '#c85045'
type ExtractModule = typeof import('../theme/extract')
const lib = shallowRef<ExtractModule | null>(null)

interface Draft {
  seed: string
  scheme: SchemeName
  effects: Effects
  /** 'keep' = stored wallpaper, 'none' = colour only, 'new' = picked file. */
  wallpaper: 'keep' | 'none' | 'new'
}
const draft = reactive<Draft>(initial())
const upload = shallowRef<{ url: string; blob: Blob; width: number; height: number; originalSize: number } | null>(null)
const extraction = ref<Extraction | null>(null)
const processing = ref(false)
const saving = ref(false)
const dragging = ref(false)
const error = ref('')
const notice = ref('')
const fileInput = ref<HTMLInputElement | null>(null)

function initial(): Draft {
  return {
    seed: theme.value?.source_color ?? DEFAULT_SEED,
    scheme: (theme.value?.scheme as SchemeName | null) ?? 'tonal-spot',
    effects: { ...(theme.value?.effects ?? DEFAULT_EFFECTS) },
    wallpaper: theme.value?.wallpaper ? 'keep' : 'none',
  }
}

const shownWallpaper = computed(() =>
  draft.wallpaper === 'new' ? upload.value?.url ?? null : draft.wallpaper === 'keep' ? theme.value?.wallpaper ?? null : null)
const palettes = computed<Palettes | null>(() => lib.value?.palettesFromSeed(draft.seed, draft.scheme) ?? null)
const dirty = computed(() => {
  const saved = initial()
  return draft.wallpaper === 'new' || draft.wallpaper !== saved.wallpaper || draft.seed !== saved.seed
    || draft.scheme !== saved.scheme || JSON.stringify(draft.effects) !== JSON.stringify(saved.effects)
})
const candidates = computed(() => {
  const list = [...(extraction.value?.seeds ?? [])]
  for (const extra of [theme.value?.source_color, DEFAULT_SEED]) if (extra && !list.includes(extra)) list.push(extra)
  return list
})
const schemes = computed(() => lib.value ? Object.entries(lib.value.SCHEMES).map(([key, value]) => ({ key: key as SchemeName, label: value.label })) : [])
const SWATCHES = [['accent', '主色'], ['accent-container', '主色容器'], ['secondary-container', '次要容器'], ['info', '第三色'], ['surface', '表面'], ['surface-high', '高层表面'], ['text', '文字'], ['bg', '背景']] as const

// Live preview across the whole site while editing.
watch([palettes, shownWallpaper, () => ({ ...draft.effects })], ([p, wallpaper, effects]) => {
  if (!p) return
  setPreview(dirty.value ? { palettes: p, wallpaper, effects } : null)
}, { deep: true })

async function analyse(source: Blob) {
  const bitmap = await createImageBitmap(source)
  try { return { bitmap, extraction: lib.value!.extract(bitmap) } }
  catch (e) { bitmap.close(); throw e }
}

onMounted(async () => {
  lib.value = await import('../theme/extract')
  // Offer the stored wallpaper's own colour candidates too.
  const url = theme.value?.wallpaper
  if (!url) return
  try {
    const response = await fetch(url)
    if (!response.ok) return
    const { bitmap, extraction: result } = await analyse(await response.blob())
    bitmap.close()
    if (draft.wallpaper === 'keep') extraction.value = result
  } catch { /* candidates are optional */ }
})

async function pick(file: File | undefined) {
  if (!file || !lib.value) return
  error.value = notice.value = ''
  if (!file.type.startsWith('image/')) { error.value = '请选择图片文件'; return }
  processing.value = true
  try {
    const { bitmap, extraction: result } = await analyse(file)
    const compressed = await lib.value.compress(bitmap).finally(() => bitmap.close())
    if (compressed.blob.size > 8 * 1024 * 1024) throw new Error('压缩后仍超过 8 MiB，请换一张图片')
    if (upload.value) URL.revokeObjectURL(upload.value.url)
    upload.value = { url: URL.createObjectURL(compressed.blob), blob: compressed.blob, width: compressed.width, height: compressed.height, originalSize: file.size }
    extraction.value = result
    transition(() => {
      draft.wallpaper = 'new'
      draft.seed = result.seeds[0] ?? draft.seed
      draft.scheme = result.scheme
    })
  } catch (e) {
    error.value = (e as Error).message || '无法读取图片'
  } finally {
    processing.value = false
    if (fileInput.value) fileInput.value.value = ''
  }
}

function choose<K extends 'seed' | 'scheme'>(key: K, value: Draft[K], event?: MouseEvent) {
  if (draft[key] === value) return
  transition(() => { draft[key] = value }, event?.detail ? { x: event.clientX, y: event.clientY } : undefined)
}
function onColorInput(event: Event) {
  draft.seed = (event.target as HTMLInputElement).value
}
function dropWallpaper() {
  transition(() => { draft.wallpaper = 'none' })
}
function restoreWallpaper() {
  transition(() => { draft.wallpaper = upload.value ? 'new' : 'keep' })
}

function base64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '')
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(blob)
  })
}

function clearUpload() {
  if (upload.value) URL.revokeObjectURL(upload.value.url)
  upload.value = null
}

async function save() {
  if (!palettes.value || saving.value) return
  saving.value = true
  error.value = notice.value = ''
  try {
    const saved = await blogRequest<SiteTheme>('/manage/theme', {
      image: draft.wallpaper === 'new' && upload.value ? await base64(upload.value.blob) : null,
      keep_wallpaper: draft.wallpaper === 'keep',
      palettes: palettes.value,
      source_color: draft.seed,
      scheme: draft.scheme,
      effects: draft.effects,
    })
    clearUpload()
    setPreview(null)
    applyTheme(saved)
    Object.assign(draft, initial())
    notice.value = '外观已保存，所有访客下次打开页面时生效。'
  } catch (e) { error.value = (e as Error).message }
  finally { saving.value = false }
}

function discard() {
  clearUpload()
  error.value = notice.value = ''
  transition(() => {
    Object.assign(draft, initial())
    setPreview(null)
  })
}

async function reset() {
  if (saving.value || !window.confirm('移除壁纸并恢复默认配色？')) return
  saving.value = true
  error.value = notice.value = ''
  try {
    const saved = await blogRequest<SiteTheme>('/manage/theme/reset', {})
    clearUpload()
    extraction.value = null
    transition(() => {
      setPreview(null)
      applyTheme(saved)
      Object.assign(draft, initial())
    })
    notice.value = '已恢复默认外观。'
  } catch (e) { error.value = (e as Error).message }
  finally { saving.value = false }
}

const fmtSize = (n: number) => n >= 1048576 ? (n / 1048576).toFixed(2) + ' MiB' : Math.max(1, Math.round(n / 1024)) + ' KiB'

onBeforeUnmount(() => { clearUpload(); setPreview(null) })
</script>

<template>
  <section class="manage-card studio" aria-labelledby="studio-title">
    <header class="manage-card-header">
      <span class="manage-icon studio-icon"><UiIcon name="palette" :size="20" /></span>
      <div><h2 id="studio-title">外观与主题色</h2><p>上传壁纸自动取色（Material You），或直接选择种子色 · 修改实时预览全站</p></div>
    </header>
    <p v-if="error" class="manage-message is-error" role="alert"><UiIcon name="alert" :size="18" />{{ error }}</p>
    <p v-if="notice" class="manage-message" role="status"><UiIcon name="check" :size="18" />{{ notice }}</p>
    <div class="studio-layout">
      <div class="studio-media">
        <button
          type="button" class="studio-drop" :class="{ dragging, busy: processing, filled: !!shownWallpaper }" :disabled="processing || saving"
          :aria-label="shownWallpaper ? '更换壁纸' : '选择壁纸'" data-no-ripple
          @click="fileInput?.click()" @dragenter.prevent="dragging = true" @dragover.prevent="dragging = true" @dragleave.prevent="dragging = false" @drop.prevent="dragging = false; pick($event.dataTransfer?.files?.[0])"
        >
          <Transition name="studio-fade" mode="out-in">
            <img v-if="shownWallpaper" :key="shownWallpaper" :src="shownWallpaper" alt="" :style="{ filter: `blur(${draft.effects.blur / 4}px)` }" />
            <span v-else class="studio-swatch-bg" :style="{ background: palettes ? `linear-gradient(135deg, ${palettes[resolvedMode]['accent-container']}, ${palettes[resolvedMode].bg} 70%)` : undefined }" />
          </Transition>
          <span class="studio-drop-hint" :class="{ overlay: !!shownWallpaper }">
            <UiIcon :name="processing ? 'refresh' : 'upload'" :size="26" :class="{ spinning: processing }" />
            <strong>{{ processing ? '正在压缩并取色…' : shownWallpaper ? '点击或拖放更换壁纸' : '点击或拖放图片到这里' }}</strong>
            <small>长边压缩至 2560 px，WebP 编码</small>
          </span>
        </button>
        <input ref="fileInput" type="file" accept="image/*" hidden @change="pick(($event.target as HTMLInputElement).files?.[0])" />
        <div class="studio-media-meta">
          <small v-if="draft.wallpaper === 'new' && upload">新壁纸 · {{ upload.width }}×{{ upload.height }} · {{ fmtSize(upload.originalSize) }} → {{ fmtSize(upload.blob.size) }}</small>
          <small v-else-if="draft.wallpaper === 'keep'">当前壁纸</small>
          <small v-else>纯色背景（无壁纸）</small>
          <button v-if="shownWallpaper" type="button" class="manage-button" :disabled="saving" @click="dropWallpaper">不使用壁纸</button>
          <button v-else-if="upload || theme?.wallpaper" type="button" class="manage-button" :disabled="saving" @click="restoreWallpaper">恢复壁纸</button>
        </div>
      </div>

      <div class="studio-controls">
        <fieldset>
          <legend>种子色<small v-if="extraction"> · 色彩丰富度 {{ extraction.colorfulness.toFixed(1) }}</small></legend>
          <div class="seed-list" role="radiogroup" aria-label="种子色">
            <button v-for="(color, index) in candidates" :key="color" type="button" role="radio" class="seed" :aria-checked="draft.seed === color" :aria-label="(index === 0 && extraction ? '推荐 ' : '') + color" :title="color" :style="{ '--seed': color }" @click="choose('seed', color, $event)">
              <UiIcon v-if="draft.seed === color" name="check" :size="16" />
            </button>
            <label class="seed seed-custom" title="自定义颜色" :style="{ '--seed': draft.seed }">
              <UiIcon name="add" :size="16" />
              <input type="color" :value="draft.seed" aria-label="自定义种子色" @input="onColorInput" />
            </label>
            <code class="seed-hex">{{ draft.seed }}</code>
          </div>
        </fieldset>

        <fieldset>
          <legend>配色方案<small v-if="extraction"> · 推荐 {{ lib?.SCHEMES[extraction.scheme].label }}</small></legend>
          <div class="scheme-list" role="radiogroup" aria-label="配色方案">
            <button v-for="item in schemes" :key="item.key" type="button" role="radio" class="scheme" :aria-checked="draft.scheme === item.key" @click="choose('scheme', item.key, $event)">
              <UiIcon v-if="draft.scheme === item.key" name="check" :size="15" />{{ item.label }}
            </button>
          </div>
        </fieldset>

        <fieldset v-if="palettes" class="palette-preview">
          <legend>生成的配色</legend>
          <div v-for="mode in (['dark', 'light'] as const)" :key="mode" class="palette-row" :style="{ background: palettes[mode].bg, color: palettes[mode].text }">
            <span class="palette-mode">{{ mode === 'dark' ? '深色' : '浅色' }}</span>
            <span v-for="[key, label] in SWATCHES" :key="key" class="palette-chip" :title="`${label} ${palettes[mode][key]}`" :style="{ background: palettes[mode][key] }" />
          </div>
        </fieldset>

        <fieldset class="effects" :disabled="!shownWallpaper">
          <legend>壁纸效果<small v-if="!shownWallpaper"> · 仅在使用壁纸时生效</small></legend>
          <label><span>背景模糊</span><input v-model.number="draft.effects.blur" type="range" min="0" max="40" step="1" /><output>{{ draft.effects.blur }} px</output></label>
          <label><span>遮罩强度</span><input v-model.number="draft.effects.dim" type="range" min="0" max="95" step="1" /><output>{{ draft.effects.dim }}%</output></label>
          <label><span>卡片不透明度</span><input v-model.number="draft.effects.glass" type="range" min="30" max="100" step="1" /><output>{{ draft.effects.glass }}%</output></label>
        </fieldset>

        <div class="studio-actions">
          <button type="button" class="manage-button" :disabled="saving || (!theme?.palettes && !theme?.wallpaper)" @click="reset">恢复默认</button>
          <span class="studio-spacer" />
          <Transition name="studio-fade"><button v-if="dirty" type="button" class="manage-button" :disabled="saving" @click="discard">放弃更改</button></Transition>
          <button type="button" class="manage-button primary" :disabled="saving || processing || !dirty || !palettes" @click="save">
            <UiIcon v-if="saving" name="refresh" :size="16" class="spinning" />{{ saving ? '保存中…' : '保存' }}
          </button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.studio-icon{background:var(--accent-container)!important;color:var(--accent-dark)!important}
.studio .manage-message{margin-top:16px}
.studio-layout{display:grid;grid-template-columns:minmax(0,1.15fr) minmax(0,1fr);gap:clamp(18px,3vw,32px);margin-top:24px}
.studio-media{display:grid;gap:10px;align-content:start}
.studio-drop{position:relative;display:block;width:100%;aspect-ratio:16/10;padding:0;overflow:hidden;border:2px dashed var(--border);border-radius:var(--shape-lg);background:var(--surface-lowest);cursor:pointer;color:var(--text-muted);transition:border-color var(--motion-fast),transform var(--motion-standard) var(--ease-emphasized),box-shadow var(--motion-standard)}
.studio-drop.filled{border-style:solid;border-color:var(--pane-border)}
.studio-drop:hover,.studio-drop:focus-visible{border-color:var(--accent);outline:none}
.studio-drop.dragging{border-color:var(--accent);transform:scale(1.015);box-shadow:0 0 0 6px color-mix(in srgb,var(--accent) 16%,transparent)}
.studio-drop:active{transform:none}
.studio-drop img,.studio-swatch-bg{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;transition:filter var(--motion-standard)}
.studio-drop-hint{position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px;padding:16px;text-align:center}
.studio-drop-hint strong{font-size:14px;font-weight:600;color:var(--text)}
.studio-drop-hint small{font-size:11px}
.studio-drop-hint.overlay{opacity:0;background:color-mix(in srgb,var(--shadow) 55%,transparent);color:#fff;transition:opacity var(--motion-standard)}
.studio-drop-hint.overlay strong{color:#fff}
.studio-drop:is(:hover,:focus-visible,.dragging,.busy) .studio-drop-hint.overlay{opacity:1}
.studio-media-meta{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;color:var(--text-muted);font-variant-numeric:tabular-nums}
.studio-controls{display:grid;gap:18px;align-content:start;min-width:0}
fieldset{min-width:0;margin:0;padding:0;border:0}
legend{margin-bottom:10px;padding:0;font-size:13px;font-weight:600;color:var(--text)}
legend small{font-weight:400;color:var(--text-muted)}
fieldset:disabled{opacity:.5}
.seed-list{display:flex;flex-wrap:wrap;align-items:center;gap:10px}
.seed{position:relative;display:grid;place-items:center;width:40px;height:40px;padding:0;border:0;border-radius:50%;background:var(--seed);color:#fff;cursor:pointer;box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--text) 18%,transparent);transition:border-radius var(--motion-standard) var(--ease-spring),scale var(--motion-standard) var(--ease-spring),box-shadow var(--motion-fast)}
.seed:hover{scale:1.08}
.seed[aria-checked=true]{border-radius:14px;box-shadow:0 0 0 3px var(--bg),0 0 0 5px var(--seed)}
.seed .ui-icon{filter:drop-shadow(0 1px 2px #0008)}
.seed-custom{background:conic-gradient(from 0deg,#f44,#fd4,#4f6,#4df,#46f,#e4f,#f44);overflow:hidden}
.seed-custom input{position:absolute;inset:0;opacity:0;cursor:pointer;width:100%;height:100%;padding:0;border:0}
.seed-custom:focus-within{box-shadow:0 0 0 3px var(--accent)}
.seed-hex{margin-inline-start:4px;padding:4px 10px;border-radius:var(--shape-full);background:var(--surface-high);color:var(--text-muted);font-size:12px}
.scheme-list{display:flex;flex-wrap:wrap;gap:8px}
.scheme{display:inline-flex;align-items:center;gap:5px;min-height:34px;padding:0 12px;border:1px solid var(--border);border-radius:8px;background:transparent;color:var(--text);cursor:pointer;font-size:12px}
.scheme:hover{background:var(--surface-high)}
.scheme[aria-checked=true]{background:var(--secondary-container);color:var(--on-secondary-container);border-color:transparent}
.palette-preview{display:grid;gap:6px}
.palette-row{display:flex;align-items:center;gap:6px;padding:8px 10px;border-radius:var(--shape-md);border:1px solid var(--pane-border);transition:background-color var(--motion-slow)}
.palette-mode{width:3em;font-size:12px;font-weight:600}
.palette-chip{flex:1;height:26px;border-radius:8px;box-shadow:inset 0 0 0 1px #8883;transition:background-color var(--motion-slow)}
.palette-chip:first-of-type{border-radius:13px 8px 8px 13px}
.palette-chip:last-of-type{border-radius:8px 13px 13px 8px}
.effects{display:grid;gap:8px}
.effects label{display:grid;grid-template-columns:6.5em 1fr 4em;align-items:center;gap:12px;font-size:13px;color:var(--text-muted)}
.effects output{text-align:end;font-variant-numeric:tabular-nums;color:var(--text)}
input[type=range]{width:100%;padding:0;border:0;background:transparent;box-shadow:none}
.studio-actions{display:flex;flex-wrap:wrap;align-items:center;gap:8px;padding-top:6px;border-top:1px solid var(--border)}
.studio-actions>*{margin-top:12px}
.studio-spacer{flex:1}
.spinning{animation:studio-spin 1s linear infinite}
@keyframes studio-spin{to{transform:rotate(360deg)}}
.studio-fade-enter-active,.studio-fade-leave-active{transition:opacity var(--motion-standard) ease}
.studio-fade-enter-from,.studio-fade-leave-to{opacity:0}
@media(max-width:860px){.studio-layout{grid-template-columns:minmax(0,1fr)}}
</style>
