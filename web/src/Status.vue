<script setup lang="ts">
import { statusClass, states } from './model'
defineProps<{ value: string }>()
</script>
<template>
  <span class="badge" :class="statusClass(value)"
    ><i class="dot"></i><slot>{{ states[value] || value }}</slot></span
  >
</template>
