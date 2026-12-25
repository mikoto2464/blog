<script setup lang="ts">
import {onBeforeUnmount,ref,watch} from 'vue'
import UiIcon from '../components/UiIcon.vue'
import BlogComments from '../components/BlogComments.vue'
import BlogArticleBody from '../components/BlogArticleBody.vue'
import {highlightParts} from '../posts'
import {periodLabel,useBlogTimeline} from '../composables/blogTimeline'
const {loading,loadingMore,opening,error,current,query,searching,searchEntries,setSentinel,keyword,setTimeline,positionHeight,positioning,period,archiveYears,visiblePosts,resultTotal,hasMore,dayGroups,rendered,open,back,restoreListScroll,selectPeriod,tag,tagPanel,tags,tagsLoading,tagsError,ensureTags,toggleTags,selectTag,clearFilters,more,retry}=useBlogTimeline()
const expandedYear=ref(''),expandedMonth=ref('')
watch(period,value=>{
  expandedYear.value=value&&value!=='undated'?value.slice(0,4):''
  expandedMonth.value=value.length>=7&&value!=='undated'?value.slice(0,7):''
},{immediate:true})
function toggleYear(year:string){
  expandedYear.value=expandedYear.value===year?'':year
  expandedMonth.value=''
}
function toggleMonth(month:string){expandedMonth.value=expandedMonth.value===month?'':month}
// The article count rolls up to its new value.
const shownTotal=ref(0)
let countFrame=0
watch(resultTotal,(to)=>{
  cancelAnimationFrame(countFrame)
  const from=shownTotal.value,start=performance.now(),duration=700
  if(matchMedia('(prefers-reduced-motion: reduce)').matches||from===to){shownTotal.value=to;return}
  const step=(now:number)=>{
    const t=Math.min(1,(now-start)/duration),eased=1-Math.pow(1-t,3)
    shownTotal.value=Math.round(from+(to-from)*eased)
    if(t<1)countFrame=requestAnimationFrame(step)
  }
  countFrame=requestAnimationFrame(step)
},{immediate:true})
onBeforeUnmount(()=>cancelAnimationFrame(countFrame))
</script>

<template>
  <main class="container blog" :class="{reading:current}">
    <header v-if="!current" class="blog-head">
      <h1>文章</h1>
      <Transition name="count-pop"><p v-if="resultTotal&&!loading" class="blog-count" :aria-label="'共 '+resultTotal+' 篇'"><b aria-hidden="true">{{shownTotal}}</b><span aria-hidden="true">篇</span></p></Transition>
    </header>
    <div v-if="error" class="blog-error" role="alert"><UiIcon name="alert" :size="18"/><span>{{error}}</span><button class="btn" @click="retry">重试</button></div>
    <Transition name="blog-switch" mode="out-in" @after-enter="restoreListScroll">
      <article v-if="current" :key="current.slug" class="post-detail">
        <div class="reading-progress" aria-hidden="true" />
        <div class="post-navigation"><button class="blog-back" @click="back"><UiIcon name="back" :size="17"/>返回时间线</button><a :href="current.url" target="_blank" rel="noopener noreferrer">阅读原文 ↗</a></div>
        <header class="article-heading">
          <h1 class="post-title">{{current.title}}</h1>
          <div class="post-meta"><time class="post-date" :datetime="current.date||undefined">{{current.date||'未标日期'}}</time><button v-for="label in current.tags" :key="label" type="button" class="tag" @click="selectTag(label,true)">{{label}}</button></div>
        </header>
        <BlogArticleBody :html="rendered" />
        <BlogComments :key="current.slug" :slug="current.slug"/>
      </article>
      <div v-else key="timeline" class="blog-layout">
        <aside class="archive-sidebar" aria-labelledby="filter-heading">
          <div class="archive-panel">
            <header class="filter-header">
              <UiIcon name="filter" :size="21"/>
              <h2 id="filter-heading">筛选</h2>
              <button v-if="period||tag||query" type="button" class="filter-reset" @click="clearFilters">清除全部</button>
            </header>
            <div class="blog-search" role="search">
              <UiIcon name="search" :size="20"/>
              <input v-model="query" type="search" aria-label="搜索文章" placeholder="搜索文章" autocomplete="off"/>
              <button v-if="query" type="button" class="blog-clear" aria-label="清空搜索" @click="query=''"><UiIcon name="close" :size="17"/></button>
            </div>
            <section class="filter-section">
              <nav aria-label="文章时间索引" class="archive-index">
                <div class="archive-header">
                  <h3 class="archive-title">日期</h3>
                  <button type="button" class="archive-all" :class="{active:!period}" :aria-pressed="!period" @click="selectPeriod('')"><UiIcon v-if="!period" name="check" :size="14"/>不限日期</button>
                </div>
                <div v-for="year in archiveYears" :key="year.year" class="archive-year">
                  <div class="archive-row" :class="{'has-selection':period===year.year||period.startsWith(year.year+'-')}">
                    <button type="button" class="archive-year-label archive-option" :class="{active:period===year.year}" :aria-pressed="period===year.year" @click="selectPeriod(year.year)"><span>{{periodLabel(year.year)}}</span><small>{{year.count}}</small></button>
                    <button v-if="year.year!=='undated'" type="button" class="archive-toggle" :aria-label="(expandedYear===year.year?'收起 ':'展开 ')+periodLabel(year.year)" :aria-expanded="expandedYear===year.year" :aria-controls="'archive-'+year.year" @click="toggleYear(year.year)"><UiIcon name="chevron" :size="16"/></button>
                  </div>
                  <div v-if="year.year!=='undated'" v-show="expandedYear===year.year" :id="'archive-'+year.year" class="archive-months">
                    <div v-for="month in year.months" :key="month.period" class="archive-month">
                      <div class="archive-row" :class="{'has-selection':period===month.period||period.startsWith(month.period+'-')}">
                        <button type="button" class="archive-option archive-month-label" :class="{active:period===month.period}" :aria-pressed="period===month.period" :aria-label="periodLabel(month.period)" @click="selectPeriod(month.period)"><span>{{Number(month.period.slice(5))}} 月</span><small>{{month.count}}</small></button>
                        <button type="button" class="archive-toggle" :aria-label="(expandedMonth===month.period?'收起 ':'展开 ')+periodLabel(month.period)" :aria-expanded="expandedMonth===month.period" :aria-controls="'archive-'+month.period" @click="toggleMonth(month.period)"><UiIcon name="chevron" :size="16"/></button>
                      </div>
                      <div v-show="expandedMonth===month.period" :id="'archive-'+month.period" class="archive-days">
                        <button v-for="day in month.days" :key="day.period" type="button" :aria-pressed="period===day.period" :aria-label="periodLabel(day.period)" @click="selectPeriod(day.period)">{{Number(day.period.slice(8))}} 日</button>
                      </div>
                    </div>
                  </div>
                </div>
              </nav>
            </section>
            <section class="filter-section">
              <h3 class="tag-heading"><button type="button" class="tag-toggle" :aria-expanded="tagPanel" aria-controls="blog-tags" @click="toggleTags">标签<UiIcon name="chevron" :size="16"/></button></h3>
              <div v-show="tagPanel" id="blog-tags" class="tag-panel" role="region" aria-label="全部标签" :aria-busy="tagsLoading">
                <p v-if="tagsLoading" role="status">正在加载标签…</p>
                <p v-else-if="tagsError" role="alert">{{tagsError}} <button type="button" class="btn" @click="ensureTags">重试</button></p>
                <p v-else-if="!tags.length">暂无标签</p>
                <div v-else class="tag-list">
                  <button v-for="[label,count] in tags" :key="label" type="button" class="tag-chip" :aria-pressed="tag===label" @click="selectTag(tag===label?'':label)"><UiIcon v-if="tag===label" name="check" :size="15"/><span>{{label}}</span><small>{{count}}</small></button>
                </div>
              </div>
            </section>
          </div>
        </aside>
        <section :ref="setTimeline" class="blog-list-section" :class="{'is-positioning':positioning}" :style="positionHeight?{minHeight:positionHeight+'px'}:undefined" aria-label="文章列表" :aria-busy="loading||searching||opening">
          <span class="sr-only" role="status">{{searching?'正在搜索…':opening?'正在打开…':resultTotal+' 篇文章'}}</span>
          <div v-if="tag||period||keyword" class="active-tag">
            <button v-if="keyword" type="button" class="tag-chip" aria-label="清除关键词" @click="query=''"><UiIcon name="search" :size="15"/><span>{{keyword}}</span><UiIcon name="close" :size="15"/></button>
            <button v-if="period" type="button" class="tag-chip" :aria-label="'清除日期：'+periodLabel(period)" @click="selectPeriod('')"><span>{{periodLabel(period)}}</span><UiIcon name="close" :size="15"/></button>
            <button v-if="tag" type="button" class="tag-chip" :aria-label="'清除标签：'+tag" @click="selectTag('')"><span>{{tag}}</span><UiIcon name="close" :size="15"/></button>
            <small v-if="!loading&&!tagsLoading&&!searching&&!tagsError">{{resultTotal}} 篇</small>
          </div>
          <div v-if="(loading&&!keyword)||(tag&&tagsLoading&&!visiblePosts.length)" class="blog-skeleton" aria-label="正在加载文章"><div class="skeleton"/><div class="skeleton"/><div class="skeleton"/></div>
          <div v-else-if="searching&&!searchEntries" class="blog-skeleton" aria-label="正在搜索"><div class="skeleton"/><div class="skeleton"/></div>
          <div v-else-if="tag&&tagsError" class="blog-empty"><p>{{tagsError}}</p><button type="button" class="btn" @click="ensureTags">重试</button></div>
          <div v-else-if="!visiblePosts.length" class="blog-empty"><UiIcon :name="keyword?'search':'clock'" :size="24"/><p>{{keyword?'没有找到相关文章':tag?'没有匹配的文章':'这个时间段暂无文章'}}</p><button v-if="period" class="btn" @click="selectPeriod('')">清除日期筛选</button></div>
          <div v-else :key="JSON.stringify([period,tag,keyword])" class="timeline-days">
            <section v-for="group in dayGroups" :key="group.period" class="timeline-day" :aria-label="periodLabel(group.period)">
              <header class="timeline-day-heading"><span class="timeline-dot"/><h2><time :datetime="group.period==='undated'?undefined:group.period">{{periodLabel(group.period)}}</time></h2></header>
              <div class="post-list stagger">
                <article v-for="(post,index) in group.posts" :key="post.slug" :style="{'--i':index}" class="post-card post-item" role="button" tabindex="0" @click="open(post.slug)" @keydown.enter="open(post.slug)" @keydown.space.prevent="open(post.slug)">
                  <h3 class="post-title"><span><template v-for="(part,index) in highlightParts(post.title,keyword)" :key="index"><mark v-if="part.match">{{part.text}}</mark><template v-else>{{part.text}}</template></template></span></h3>
                  <div class="post-meta" :class="{'post-meta-no-tags':!post.tags.length}"><time class="sr-only" :datetime="post.date||undefined">{{post.date||'未标日期'}}</time><span v-for="tag in post.tags" :key="tag" class="tag">{{tag}}</span></div>
                  <span class="post-card-action"><UiIcon name="arrow" :size="20"/></span>
                  <p v-if="post.snippet" class="search-snippet"><template v-for="(part,index) in highlightParts(post.snippet,keyword)" :key="index"><mark v-if="part.match">{{part.text}}</mark><template v-else>{{part.text}}</template></template></p>
                </article>
              </div>
            </section>
          </div>
          <div v-if="hasMore&&!loading" :ref="setSentinel" class="timeline-sentinel">
            <button class="load-more" :disabled="loadingMore||searching" @click="more"><UiIcon name="refresh" :size="16" :class="{spinning:loadingMore}"/>{{loadingMore?'正在加载…':keyword?'更多搜索结果':'加载更早的文章'}}</button>
          </div>
        </section>
      </div>
    </Transition>
  </main>
</template>

<style scoped>
.container.blog{max-width:var(--blog-width);padding-top:36px}
.container.blog.reading{max-width:1032px}
.blog-head{display:flex;align-items:flex-end;gap:16px;margin-bottom:28px;padding-block:8px 22px;border-bottom:1px solid var(--pane-border)}
.blog-head h1{width:fit-content;padding-inline-end:.08em;margin:0;font-size:clamp(38px,6vw,64px);line-height:1.08;font-weight:600;letter-spacing:-.045em;background:linear-gradient(100deg,var(--text) 30%,var(--accent) 75%,var(--info));-webkit-background-clip:text;background-clip:text;color:transparent;animation:title-in .8s var(--ease-decel) both}
.blog-count{display:inline-flex;align-items:baseline;gap:4px;margin:0 0 .55em;padding:4px 12px 4px 10px;border-radius:var(--shape-full);background:var(--secondary-container);color:var(--on-secondary-container);font-size:13px;line-height:1.4}
.blog-count b{font-size:15px;font-variant-numeric:tabular-nums;min-width:1.2em;text-align:end}
.count-pop-enter-active{transition:opacity .3s ease,scale .5s var(--ease-spring),translate .5s var(--ease-spring)}
.count-pop-leave-active{transition:opacity .15s ease}
.count-pop-enter-from{opacity:0;scale:.6;translate:-8px 0}
.count-pop-leave-to{opacity:0}
@keyframes title-in{from{opacity:0;translate:0 12px;filter:blur(6px)}to{opacity:1;translate:0 0;filter:blur(0)}}
.blog-search{display:flex;min-width:0;min-height:52px;align-items:center;gap:10px;margin-bottom:14px;border:1px solid transparent;border-radius:28px;background:var(--pane-high);padding:0 12px 0 16px;color:var(--text-muted);transition:border-color .2s,box-shadow .2s,background-color .2s}
.blog-search:focus-within{border-color:var(--accent);box-shadow:0 0 0 4px color-mix(in srgb,var(--accent) 18%,transparent);color:var(--accent)}
.blog-search input,.blog-search input:focus{flex:1;min-width:0;width:auto;border:0;background:transparent;outline:none;box-shadow:none;padding:12px 0;margin:0;color:var(--text);font:inherit;font-size:14px}
.blog-search input::-webkit-search-cancel-button{display:none}
.blog-clear{padding:7px;border:0;border-radius:50%;background:none;color:inherit;cursor:pointer;display:flex}
.blog-clear:hover{background:var(--accent-container);color:var(--accent-dark)}
.tag-chip{display:inline-flex;align-items:center;gap:7px;min-height:34px;padding:4px 9px;border:1px solid var(--border);border-radius:8px;background:transparent;color:var(--text);cursor:pointer;font-size:12px;max-width:100%;overflow-wrap:anywhere}
.tag-chip:hover{background:var(--surface-high)}
.tag-chip[aria-pressed=true]{background:var(--accent-container);border-color:transparent;color:var(--accent-dark)}
.tag-heading{margin:0}
.tag-toggle{width:100%;min-height:36px;display:flex;align-items:center;justify-content:space-between;padding:4px 8px;border:0;border-radius:8px;background:transparent;color:var(--text);font:inherit;font-size:13px;font-weight:600;cursor:pointer}
.tag-toggle:hover{background:var(--surface-high)}
.tag-toggle[aria-expanded=true] .ui-icon{transform:rotate(90deg)}
.tag-panel{padding:8px 2px 0}
.tag-panel p{margin:0;color:var(--text-muted);font-size:13px}
.tag-list,.active-tag{display:flex;flex-wrap:wrap;align-items:center;gap:8px}
.active-tag{margin-bottom:16px;color:var(--text-muted)}
.tag-chip small{color:inherit;opacity:.8;font-variant-numeric:tabular-nums}
.tag-chip .ui-icon{flex-shrink:0}
.blog-layout{display:grid;grid-template-columns:minmax(0,1fr) 288px;grid-template-areas:'timeline archive';gap:28px;align-items:start}
.archive-sidebar{grid-area:archive;position:sticky;top:80px;min-width:0;animation:surface-arrive .5s .08s var(--ease-decel) both}
.archive-panel{padding:18px 14px;background:var(--pane);border:1px solid var(--pane-border);backdrop-filter:var(--glass-filter);-webkit-backdrop-filter:var(--glass-filter);border-radius:var(--shape-lg);max-height:calc(100dvh - 104px);overflow:auto;scrollbar-width:thin;box-shadow:var(--elevation-1)}
.filter-header{display:flex;align-items:center;gap:9px;min-height:30px;margin-bottom:9px;padding:0 6px;color:var(--accent)}
.filter-header h2{margin:0;font-size:17px;color:var(--text);font-weight:600}
.filter-reset{margin-inline-start:auto;padding:5px 8px;border:0;border-radius:18px;background:transparent;color:var(--accent);cursor:pointer;font-size:12px}
.filter-reset:hover{background:var(--surface-high)}
.filter-section{border-top:1px solid var(--border);padding:10px 0}
.filter-section:last-child{padding-bottom:0}
.archive-index{display:grid;gap:4px}
.archive-header{display:flex;align-items:center;justify-content:space-between;gap:8px;margin:0 2px 6px;padding-inline-start:6px}
.archive-title{margin:0;font-size:13px;color:var(--text);font-weight:600}
.archive-index button{border:0;background:transparent;color:var(--text-muted);cursor:pointer;font-size:13px;line-height:1.3}
.archive-index button:hover{background:var(--surface-high);color:var(--text)}
.archive-index button[aria-pressed=true]{background:var(--accent-container);color:var(--accent-dark)}
.archive-index .archive-all{display:inline-flex;align-items:center;gap:5px;min-height:34px;padding:0 10px;border:1px solid var(--border);border-radius:20px;font-size:12px}
.archive-index .archive-all.active{border-color:transparent}
.archive-row{display:flex;align-items:center;min-width:0;gap:3px;border-radius:13px;background:color-mix(in srgb,var(--surface-soft) var(--glass-alpha),transparent);transition:background-color var(--motion-fast)}
.archive-row.has-selection{background:var(--surface-tonal)}
.archive-index .archive-option{display:flex;flex:1;align-items:center;justify-content:space-between;gap:8px;min-height:42px;min-width:0;padding:0 12px;border-radius:13px;text-align:left;font-variant-numeric:tabular-nums}
.archive-year-label{font-weight:600}
.archive-option small{font-size:11px;font-weight:400;color:var(--text-subtle)}
.archive-option.active small{color:inherit}
.archive-index .archive-toggle{display:grid;place-items:center;inline-size:38px;block-size:38px;flex:none;margin-inline-end:2px;border-radius:11px}
.archive-toggle[aria-expanded=true] .ui-icon{transform:rotate(90deg)}
.archive-index button[aria-pressed=true]{box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--accent) 35%,transparent)}
.archive-months{display:grid;gap:3px;margin:4px 0 6px;padding-inline-start:12px;animation:unfold .32s var(--ease-decel)}
.archive-days,.tag-panel{animation:unfold .32s var(--ease-decel)}
@keyframes unfold{from{opacity:0;translate:0 -6px}to{opacity:1;translate:0 0}}
.archive-months .archive-row{background:transparent}
.archive-months .archive-row.has-selection{background:var(--surface-tonal)}
.archive-months .archive-option{min-height:38px}
.archive-days{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:4px;padding:6px 2px 8px}
.archive-days button{min-height:36px;padding:0 2px;border:1px solid var(--border);border-radius:9px;font-variant-numeric:tabular-nums;font-size:12px;white-space:nowrap}
.archive-days button[aria-pressed=true]{border-color:transparent}
.blog-list-section{grid-area:timeline;min-width:0}
.blog-list-section{overflow-anchor:none}
.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap;border:0}
.timeline-days{position:relative;animation:results-reveal .38s var(--motion-ease)}
/* A rail threads the date dots together. */
.timeline-days::before{content:'';position:absolute;top:12px;bottom:12px;inset-inline-start:9px;width:2px;border-radius:1px;background:linear-gradient(var(--accent),color-mix(in srgb,var(--accent) 35%,transparent) 30%,color-mix(in srgb,var(--border) 60%,transparent));transform-origin:top;animation:rail-grow .9s .1s var(--ease-decel) both}
@keyframes rail-grow{from{scale:1 0}to{scale:1 1}}
@supports (animation-timeline: view()){
  @media(prefers-reduced-motion:no-preference){
    .timeline-day{animation:day-reveal linear both;animation-timeline:view();animation-range:entry 0% entry 55%}
  }
}
@keyframes day-reveal{from{opacity:.12}to{opacity:1}}
.timeline-day{padding-bottom:28px}
.timeline-day:last-child{padding-bottom:0}
.timeline-day-heading{position:relative;display:flex;align-items:center;gap:10px;margin:0 0 12px 5px}
.timeline-day-heading h2{font-size:13px;color:var(--text-muted);margin:0;font-weight:600}
.timeline-dot{position:relative;width:10px;height:10px;background:var(--accent);border-radius:50%;box-shadow:0 0 0 3px var(--bg),0 0 0 5px color-mix(in srgb,var(--accent) 30%,transparent)}
html.has-wallpaper .timeline-dot{box-shadow:0 0 0 4px color-mix(in srgb,var(--accent) 25%,transparent)}
/* The newest day breathes. */
.timeline-day:first-child .timeline-dot::after{content:'';position:absolute;inset:-5px;border-radius:50%;border:2px solid var(--accent);animation:dot-pulse 2.6s var(--ease-decel) infinite}
@keyframes dot-pulse{from{opacity:.8;scale:.6}to{opacity:0;scale:1.9}}
.post-list{display:grid;gap:2px}
.post-card{position:relative;padding:19px 68px 19px 22px;min-height:80px;border-radius:8px;background:var(--pane);backdrop-filter:var(--glass-filter);-webkit-backdrop-filter:var(--glass-filter);cursor:pointer;overflow:hidden;transition:background-color .22s,border-radius var(--motion-standard) var(--ease-emphasized)}
.post-card::before{content:'';position:absolute;inset-block:16px;inset-inline-start:0;width:3px;border-radius:0 3px 3px 0;background:var(--accent);scale:1 0;transition:scale var(--motion-standard) var(--ease-emphasized)}
.post-card:is(:hover,:focus-visible)::before{scale:1 1}
.post-card:first-child{border-start-start-radius:var(--shape-lg);border-start-end-radius:var(--shape-lg)}
.post-card:last-child{border-end-start-radius:var(--shape-lg);border-end-end-radius:var(--shape-lg)}
.post-card:hover,.post-card:focus-visible{background:var(--pane-high);border-radius:var(--shape-md)}
.post-card:focus-visible{outline-offset:-2px}
.post-card .post-title{transition:color var(--motion-fast),translate var(--motion-standard) var(--ease-emphasized)}
.post-card:is(:hover,:focus-visible) .post-title{color:var(--accent-dark);translate:4px 0}
.post-card .post-meta{margin:9px 0 0}
.post-card .post-meta-no-tags{margin:0}
.post-meta{display:flex;flex-wrap:wrap;align-items:center;gap:7px;margin-bottom:12px}
.post-meta-no-tags{margin-bottom:0}
.post-date{font-size:12px;letter-spacing:.04em;font-variant-numeric:tabular-nums;color:var(--text-muted);margin-right:3px}
.tag{font-size:11px;border-radius:6px;padding:2px 7px;color:var(--text-muted);background:var(--surface-high);border:0;max-width:100%;overflow-wrap:anywhere}
button.tag{cursor:pointer}
.post-card:is(:hover,:focus-visible) .tag{background:var(--surface-highest);color:var(--text)}
.tag{transition:background-color var(--motion-fast),color var(--motion-fast)}
button.tag:hover{color:var(--accent)}
.post-item .post-title{margin:0;font-size:clamp(17px,2vw,23px);line-height:1.38;font-weight:620;overflow-wrap:anywhere}
.post-title>span{min-width:0}
.post-card-action{position:absolute;inset-inline-end:20px;top:50%;transform:translateY(-50%);width:42px;height:42px;display:grid;place-items:center;border-radius:50%;background:var(--pane-high);color:var(--accent);transition:background-color .22s,color .22s,border-radius var(--motion-standard) var(--ease-spring),width var(--motion-standard) var(--ease-spring)}
.post-card:is(:hover,:focus-visible) .post-card-action{background:var(--accent);color:var(--on-accent);border-radius:14px;width:50px}
.post-card:is(:hover,:focus-visible) .post-card-action .ui-icon{transform:translateX(2px)}
.search-snippet{font-size:12px;line-height:1.9;color:var(--text-muted);margin:12px 0 0;overflow-wrap:anywhere}
mark{color:var(--accent);background:var(--accent-container);padding:0 2px;border-radius:3px}
.post-navigation{display:flex;justify-content:space-between;align-items:center;margin-bottom:30px;gap:16px}
.post-navigation a,.blog-back{color:var(--text-muted);padding:7px 11px;border-radius:20px;font-size:12px}
.blog-back{display:flex;align-items:center;gap:6px;border:0;background:var(--pane);cursor:pointer}
.blog-back:hover .ui-icon{transform:translateX(-3px)}
.post-navigation a:hover,.blog-back:hover{background:var(--pane-high);color:var(--text);text-decoration:none}
.article-heading{max-width:760px;margin:0 auto 27px;padding:12px 0 0;animation:title-in .7s .05s var(--ease-decel) both}
.article-heading .post-title{max-width:26ch;font-size:clamp(28px,5vw,52px);font-weight:630;line-height:1.18;letter-spacing:-.025em;margin:0 0 18px;overflow-wrap:anywhere}
.article-heading .post-meta{margin:0}
.post-detail :deep(.markdown-body),.post-detail :deep(.comments){max-width:760px;margin-inline:auto}
.blog-empty{display:grid;justify-items:center;gap:14px;padding:60px 20px;text-align:center;color:var(--text-muted);border:1px dashed var(--border);border-radius:20px;background:color-mix(in srgb,var(--surface) calc(var(--glass-alpha) - 30%),transparent);animation:surface-arrive .4s var(--ease-decel) both}
.blog-empty p{font-size:14px;margin:0}
.blog-error{display:flex;align-items:center;gap:12px;font-size:12px;color:var(--danger);margin:0 0 20px}
.blog-error>span{flex:1}
.blog-skeleton{display:grid;gap:16px}
.blog-skeleton>div{height:96px}
.blog-skeleton>div:nth-child(2){animation-delay:.15s}
.blog-skeleton>div:nth-child(3){animation-delay:.3s}
.timeline-sentinel{display:grid;justify-items:center;gap:12px;padding:30px 0 0}
.load-more{display:inline-flex;align-items:center;justify-content:center;gap:10px;padding:12px 24px;border-radius:24px;border:1px solid var(--border);background:var(--pane);color:var(--accent);cursor:pointer;font:inherit;font-size:12px}
.load-more:hover{background:var(--accent-container);border-color:var(--accent)}
.load-more:disabled{opacity:.6;cursor:wait}
.spinning{animation:blog-spin 1s linear infinite}
.blog-switch-enter-active{transition:opacity .32s var(--ease-decel),transform .42s var(--ease-decel)}
.blog-switch-leave-active{transition:opacity .16s var(--ease-accel),transform .16s var(--ease-accel)}
.blog-switch-enter-from{opacity:0;transform:translateY(18px) scale(.99)}
.blog-switch-leave-to{opacity:0;transform:translateY(-8px)}
html.has-wallpaper .post-detail{padding:clamp(18px,4vw,40px);border-radius:var(--shape-xl);background:var(--pane);border:1px solid var(--pane-border);backdrop-filter:var(--glass-filter);-webkit-backdrop-filter:var(--glass-filter);box-shadow:var(--elevation-2)}
.reading-progress{position:fixed;inset:0 0 auto;z-index:45;height:3px;transform-origin:left;transform:scaleX(0);background:linear-gradient(90deg,var(--accent),var(--info));pointer-events:none}
@supports (animation-timeline: scroll()){.reading-progress{animation:reading linear both;animation-timeline:scroll(root)}}
@keyframes reading{to{transform:scaleX(1)}}
@keyframes blog-spin{to{transform:rotate(360deg)}}
@keyframes results-reveal{from{opacity:0;transform:translateY(8px)}to{opacity:1;transform:translateY(0)}}
@media(max-width:960px){
  .blog-layout{grid-template-columns:minmax(0,1fr);grid-template-areas:'archive' 'timeline';gap:24px}
  .archive-sidebar{position:static}
  .archive-panel{max-height:none;padding:14px;border-radius:var(--shape-lg)}
}
@media(max-width:750px){
  .blog-head{margin-bottom:20px}
}
@media(max-width:600px){
  .container.blog{padding:14px 14px 40px}
  .blog-head{gap:12px;margin-bottom:16px;padding-block:4px 14px}
  .blog-head h1{font-size:34px}
  /* Compact filters: everything stays visible but takes a third of the height. */
  .blog-layout{gap:18px}
  .archive-panel{padding:10px;border-radius:20px}
  .filter-header{position:absolute;inset-block-start:10px;inset-inline-end:10px;margin:0;padding:0;min-height:0}
  .filter-header>.ui-icon,.filter-header h2{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
  .archive-panel{position:relative}
  .blog-search{min-height:46px;margin-bottom:8px;padding-inline:14px 8px}
  .archive-panel:has(.filter-reset) .blog-search{margin-inline-end:84px}
  .filter-reset{min-height:46px;padding-inline:12px;border-radius:23px;background:var(--pane-high)}
  .filter-section{padding:8px 0}
  .archive-index{grid-template-columns:repeat(2,minmax(0,1fr));gap:6px}
  .archive-header{grid-column:1/-1;margin-bottom:2px}
  .archive-year:has(>.archive-months:not([style*="none"])){grid-column:1/-1}
  .archive-index .archive-option{min-height:40px;padding-inline:12px 6px}
  .archive-index .archive-toggle{inline-size:34px;block-size:34px}
  .tag-toggle{min-height:40px}
  .timeline-day{padding-bottom:20px}
  .post-detail{margin-inline:-6px}
  html.has-wallpaper .post-detail{padding:16px 14px 20px;border-radius:24px}
  .post-navigation{margin-bottom:18px}
  .markdown-body{font-size:16px}
  .post-card{padding:17px 60px 17px 16px;min-height:76px}
  .post-card-action{inset-inline-end:13px;width:34px;height:34px;--action-size:34px}
  .article-heading{border-radius:var(--shape-lg)}
}
@media(hover:none){
  .post-card:hover:not(:focus-visible){background:var(--pane);border-radius:8px}
  .post-card:first-child:hover:not(:focus-visible){border-start-start-radius:var(--shape-lg);border-start-end-radius:var(--shape-lg)}
  .post-card:last-child:hover:not(:focus-visible){border-end-start-radius:var(--shape-lg);border-end-end-radius:var(--shape-lg)}
  .post-card:hover:not(:focus-visible) .post-title{color:inherit;translate:none}
  .post-card:hover:not(:focus-visible)::before{scale:1 0}
  .post-card:hover:not(:focus-visible) .post-card-action{background:var(--pane-high);color:var(--accent);border-radius:50%;width:var(--action-size,42px)}
  .post-card:hover:not(:focus-visible) .tag{background:var(--surface-high);color:var(--text-muted)}
}
@media(prefers-reduced-motion:reduce){
  .post-card,.post-card-action,.blog-switch-enter-active,.blog-switch-leave-active,.blog-search{transition:none}
  .spinning,.timeline-days,.timeline-days::before,.blog-head h1,.article-heading,.archive-months,.archive-days,.tag-panel{animation:none}
  .timeline-day:first-child .timeline-dot::after{display:none}
  .reading-progress{display:none}
}
</style>
