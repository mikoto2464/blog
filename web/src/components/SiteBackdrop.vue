<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { activeWallpaper } from '../theme'

// Decode off-screen, then cross-fade: the old layer fades out while the new
// one settles from a slight zoom.
interface Layer { id: number; url: string; loaded: boolean; leaving: boolean }
const layers = ref<Layer[]>([])
let next = 0
watch(activeWallpaper, url => {
  for (const layer of layers.value) layer.leaving = true
  window.setTimeout(() => { layers.value = layers.value.filter(layer => !layer.leaving) }, 900)
  if (!url) return
  const image = new Image()
  image.decoding = 'async'
  image.onload = () => {
    if (activeWallpaper.value !== url) return
    const layer: Layer = { id: next++, url, loaded: false, leaving: false }
    layers.value.push(layer)
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const shown = layers.value.find(item => item.id === layer.id)
      if (shown) shown.loaded = true
    }))
  }
  image.src = url
}, { immediate: true })

// Gentle parallax: the wallpaper drifts slower than the page.
let frame = 0
const reduce = window.matchMedia('(prefers-reduced-motion: reduce)')
function onScroll() {
  if (frame || reduce.matches) return
  frame = requestAnimationFrame(() => {
    frame = 0
    document.documentElement.style.setProperty('--parallax', `${-Math.min(window.scrollY, 2400) * 0.02}px`)
  })
}
onMounted(() => window.addEventListener('scroll', onScroll, { passive: true }))
onBeforeUnmount(() => window.removeEventListener('scroll', onScroll))
</script>

<template>
  <div class="site-backdrop" aria-hidden="true">
    <div class="site-ambient"><i /><i /><i /></div>
    <div v-for="layer in layers" :key="layer.id" class="site-wallpaper" :class="{ loaded: layer.loaded && !layer.leaving, leaving: layer.leaving }" :style="{ backgroundImage: `url('${layer.url}')` }" />
    <div v-if="layers.length" class="site-scrim" />
  </div>
</template>
