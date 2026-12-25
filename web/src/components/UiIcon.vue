<script setup lang="ts">
withDefaults(defineProps<{name:string;size?:number}>(),{size:22})
const paths:Record<string,string>={
 overview:'M4 4h6v7H4zM14 4h6v4h-6zM14 12h6v8h-6zM4 15h6v5H4z',
 traffic:'M4 20h16M7 16V9M12 16V4M17 16v-5',
 nodes:'M4 4h16v6H4zM4 14h16v6H4zM7 7h.01M7 17h.01M11 7h6M11 17h6',
 landing:'M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5',
 forwards:'M4 7h13m-4-4 4 4-4 4M20 17H7m4-4-4 4 4 4',
 products:'m12 3 9 5-9 5-9-5 9-5ZM3 8v9l9 5 9-5V8M12 13v9',
 routes:'M6 3v12a5 5 0 0 0 5 5h7M3 6l3-3 3 3M15 17l3 3-3 3M6 10h9a4 4 0 0 0 4-4V3',
 users:'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8ZM17 4a4 4 0 0 1 0 7M22 21v-2a4 4 0 0 0-3-3.87',
 user:'M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2m12-14a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z',
 groups:'M3 7h7l2 2h9v11H3zM3 7V4h7l2 2h7v3M8 15h8M12 11v8',
 invites:'M4 5h16v5a2 2 0 0 0 0 4v5H4v-5a2 2 0 0 0 0-4V5ZM15 5v3m0 3v2m0 3v3',
 settings:'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM9 3l-.5 2-2 .9-2-.6-2 3.4 1.5 1.5v2.5L2.5 14l2 3.4 2-.6 2 .9.5 2.3h4l.5-2.3 2-.9 2 .6 2-3.4-1.5-1.3v-2.5L20 8.7l-2-3.4-2 .6-2-.9-.5-2H9Z',
 quick:'m13 2-3 8H5l6 12 3-8h5L13 2Z',
 task:'M8 4h8v4H8zM8 6H5v15h14V6h-3M8 12h8M8 16h5',
 menu:'M4 6h16M4 12h16M4 18h16',close:'m6 6 12 12M6 18 18 6',add:'M12 5v14M5 12h14',
 search:'M21 21l-5-5M18 10a8 8 0 1 0-16 0 8 8 0 0 0 16 0Z',
 tag:'M3 4h8l10 10-7 7L3 10V4Zm4 4h.01',
 filter:'M4 6h16M7 12h10M10 18h4',
 more:'M12 5h.01M12 12h.01M12 19h.01',check:'m5 12 4 4L19 6',
 chevron:'m9 5 7 7-7 7',back:'m15 5-7 7 7 7',arrow:'M5 12h14m-6-6 6 6-6 6',
 refresh:'M20 7v5h-5M4 17v-5h5M6.1 6.1A8 8 0 0 1 19 9M5 15a8 8 0 0 0 12.9 2.9',
 alert:'M12 9v4m0 4h.01M12 3 2 21h20L12 3Z',clock:'M12 8v5l3 2M22 12a10 10 0 1 0-20 0 10 10 0 0 0 20 0Z',
 copy:'M9 9h12v12H9zM15 5V3H3v12h2',delete:'M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7',
 logout:'M9 3H4v18h5M10 12h11m-5-5 5 5-5 5',panel:'M3 3h18v18H3zM3 9h18M9 9v12',
 probe:'M3 12h4l3-8 4 16 3-8h4',activity:'M3 12h4l3-8 4 16 3-8h4',
 image:'M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15 9h.01',palette:'M12 3a9 9 0 1 0 0 18c1.1 0 1.5-.8 1.5-1.6 0-.9-.7-1.3-.7-2.1 0-.9.7-1.5 1.6-1.5H17a4 4 0 0 0 4-4c0-4.4-4-8.8-9-8.8ZM7.5 12h.01M9.5 7.5h.01M14.5 7.5h.01',
 upload:'M12 16V4m-5 5 5-5 5 5M4 16v4h16v-4',eye:'M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12Zm10 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',globe:'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18ZM3 12h18M12 3c2.5 2.5 3.8 5.5 3.8 9S14.5 18.5 12 21c-2.5-2.5-3.8-5.5-3.8-9S9.5 5.5 12 3Z',
 cpu:'M7 7h10v10H7zM10 10h4v4h-4zM9 3v4m6-4v4M9 17v4m6-4v4M3 9h4m-4 6h4m10-6h4m-4 6h4',memory:'M3 8h18v8H3zM7 8v8m5-8v8m5-8v8M6 16v3m12-3v3',disk:'M4 4h16v16H4zM8 16h.01M4 13h16',server:'M4 4h16v6H4zM4 14h16v6H4zM7 7h.01M7 17h.01',
 up:'M12 19V5m-6 6 6-6 6 6',down:'M12 5v14m6-6-6 6-6-6',lock:'M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4',
 moon:'M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z',sun:'M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10ZM12 1v2m0 18v2M4.2 4.2l1.4 1.4m12.8 12.8 1.4 1.4M1 12h2m18 0h2M4.2 19.8l1.4-1.4M18.4 5.6l1.4-1.4',auto:'M12 21a9 9 0 1 0 0-18v18ZM12 3a9 9 0 0 1 0 18',sparkle:'M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3ZM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8L19 16Z',
 terminal:'m5 7 4 4-4 4M12 17h7',pause:'M8 5v14M16 5v14',shield:'m12 2 9 4v6c0 6-9 10-9 10S3 18 3 12V6l9-4Zm-4 9 3 3 5-5'
}
</script>
<template><svg :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" class="ui-icon"><path :d="paths[name]??paths.panel" /></svg></template>
<style scoped>.ui-icon{display:inline-block;flex-shrink:0;vertical-align:middle}</style>
