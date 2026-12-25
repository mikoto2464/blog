<script setup lang="ts">
import { progress, progressVisible } from '../ui/progress'
</script>

<template>
  <div class="top-progress" :class="{ visible: progressVisible }" role="progressbar" aria-label="正在加载" :aria-hidden="!progressVisible" :aria-valuenow="Math.round(progress * 100)" aria-valuemin="0" aria-valuemax="100">
    <i :style="{ transform: `scaleX(${progress})` }" />
  </div>
</template>
