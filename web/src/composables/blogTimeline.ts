import {computed,nextTick,onBeforeUnmount,onMounted,ref,watch} from 'vue'
import {useRoute,useRouter} from 'vue-router'
import {BlogRequestError,fetchPost,fetchPostList,fetchTimeline,fetchSearchIndex,renderMarkdown,searchableText,type ArchiveMonth,type Post,type PostMeta} from '../posts'

export const periodLabel=(value:string)=>{
  if(value==='undated')return '未标日期'
  const [year,month,day]=value.split('-')
  return `${year} 年${month?` ${Number(month)} 月`:''}${day?` ${Number(day)} 日`:''}`
}

function validPeriod(value:string){
  if(value===''||value==='undated')return true
  if(!/^[1-9]\d{3}(?:-(?:0[1-9]|1[0-2])(?:-(?:0[1-9]|[12]\d|3[01]))?)?$/.test(value))return false
  if(value.length!==10)return true
  const date=new Date(`${value}T00:00:00Z`)
  return !Number.isNaN(date.getTime())&&date.toISOString().slice(0,10)===value
}

export function useBlogTimeline(){
  const route=useRoute(),router=useRouter()
  const posts=ref<PostMeta[]>([]),archive=ref<ArchiveMonth[]>([]),total=ref(0)
  const loading=ref(true),loadingMore=ref(false),opening=ref(false),error=ref('')
  const current=ref<Post|null>(null),searching=ref(false)
  const query=computed({
    get:()=>typeof route.query.q==='string'?route.query.q:'',
    set:(value:string)=>{void router.replace({query:{...route.query,q:value||undefined}})},
  })
  const articleSlug=computed(()=>typeof route.query.post==='string'?route.query.post:'')
  const searchEntries=ref<(PostMeta&{text:string})[]|null>(null)
  const nextCursor=ref<string|null>(null),revision=ref(''),sentinel=ref<HTMLElement>()
  const keyword=computed(()=>query.value.trim())
  const batch=ref(10),searchLimit=ref(10)
  const timeline=ref<HTMLElement>(),positionHeight=ref(0),positioning=ref(false)
  const period=computed(()=>typeof route.query.archive==='string'&&validPeriod(route.query.archive)?route.query.archive:'')
  const tag=computed(()=>typeof route.query.tag==='string'?route.query.tag:'')
  const tagPanel=ref(false),catalog=ref<PostMeta[]|null>(null)
  const tagsLoading=ref(false),tagsError=ref('')
  let catalogRequest:Promise<void>|undefined
  const tags=computed(()=>{
    const counts=new Map<string,number>()
    for(const post of catalog.value??[])for(const value of new Set(post.tags)){
      if(value)counts.set(value,(counts.get(value)??0)+1)
    }
    return [...counts].sort(([a,aCount],[b,bCount])=>bCount-aCount||a.localeCompare(b,'zh-CN'))
  })
  const matchesFilters=(post:PostMeta)=>(!period.value||(period.value==='undated'?!post.date:post.date.startsWith(period.value)))
    &&(!tag.value||post.tags.includes(tag.value))
  const taggedPosts=computed(()=>tag.value?(catalog.value??[]).filter(matchesFilters):[])
  function ensureTags(){
    if(catalog.value)return Promise.resolve()
    if(catalogRequest)return catalogRequest
    tagsLoading.value=true;tagsError.value=''
    catalogRequest=fetchPostList().then(posts=>{catalog.value=posts}).catch(e=>{
      tagsError.value=e.message??'标签加载失败'
    }).finally(()=>{tagsLoading.value=false;catalogRequest=undefined})
    return catalogRequest
  }
  function toggleTags(){
    tagPanel.value=!tagPanel.value
    if(tagPanel.value)void ensureTags()
  }
  const archiveTotal=computed(()=>archive.value.reduce((n,month)=>n+month.count,0))
  const archiveYears=computed(()=>{
    const years:{year:string;count:number;months:ArchiveMonth[]}[]=[]
    for(const month of archive.value){
      const year=month.period==='undated'?'undated':month.period.slice(0,4)
      let group=years.find(group=>group.year===year)
      if(!group){group={year,count:0,months:[]};years.push(group)}
      group.count+=month.count;group.months.push(month)
    }
    return years
  })
  const searchResults=computed(()=>{
    const needle=keyword.value.toLowerCase()
    if(!needle)return []
    return (searchEntries.value??[]).filter(matchesFilters).flatMap(post=>{
      const match=post.text.toLowerCase().indexOf(needle)
      if(!`${post.title} ${post.tags.join(' ')}`.toLowerCase().includes(needle)&&match<0)return []
      const start=Math.max(0,match-30)
      return [{...post,snippet:(start?'…':'')+post.text.slice(start,start+160)+(post.text.length>start+160?'…':'')}]
    }).sort((a,b)=>b.date.localeCompare(a.date)||a.slug.localeCompare(b.slug))
  })
  const visiblePosts=computed(()=>keyword.value?searchResults.value.slice(0,searchLimit.value)
    :(tag.value?taggedPosts.value.slice(0,searchLimit.value):posts.value).map(post=>({...post,snippet:''})))
  const resultTotal=computed(()=>keyword.value?searchResults.value.length:tag.value?taggedPosts.value.length:total.value)
  const hasMore=computed(()=>keyword.value||tag.value?searchLimit.value<resultTotal.value:!!nextCursor.value)
  const dayGroups=computed(()=>{
    const groups:{period:string;posts:typeof visiblePosts.value}[]=[]
    for(const post of visiblePosts.value){
      const day=post.date||'undated'
      let group=groups.at(-1)
      if(!group||group.period!==day){group={period:day,posts:[]};groups.push(group)}
      group.posts.push(post)
    }
    return groups
  })
  const rendered=computed(()=>current.value?renderMarkdown(current.value.body,current.value.url):'')
  let sequence=0,openSequence=0,listScroll=0,restoreScroll=false,observer:IntersectionObserver|undefined,controller:AbortController|undefined
  const articlePositions=new Map<string,number>()
  let mounted=false,disposed=false
  let positionSequence=0,scrollFrame=0,searchTimer:ReturnType<typeof setTimeout>|undefined
  function cancelPosition(){
    ++positionSequence;cancelAnimationFrame(scrollFrame)
    positioning.value=false;positionHeight.value=0
  }
  function beginPosition(){
    // Keep the document tall while replacing a long list with a shorter one.
    // Otherwise browser scroll clamping jumps before the animation can start.
    const height=timeline.value?.getBoundingClientRect().height??0
    clearTimeout(searchTimer);cancelPosition();positionHeight.value=height;positioning.value=true
    return positionSequence
  }
  async function positionResults(request:number){
    await nextTick()
    if(disposed||request!==positionSequence)return
    if(!timeline.value){cancelPosition();return}
    const start=window.scrollY
    const desired=Math.max(0,timeline.value.getBoundingClientRect().top+start-24)
    // A single result can be shorter than the viewport. Measure its final
    // scroll range in the same frame so releasing the spacer cannot jump.
    const held=timeline.value.style.minHeight
    timeline.value.style.minHeight=''
    const maximum=Math.max(0,document.documentElement.scrollHeight-window.innerHeight)
    timeline.value.style.minHeight=held
    const target=Math.min(desired,maximum)
    const distance=target-start
    const finish=()=>{positionHeight.value=0;positioning.value=false}
    if(window.matchMedia('(prefers-reduced-motion: reduce)').matches||Math.abs(distance)<2){
      window.scrollTo({top:target,behavior:'instant'});finish();return
    }
    const duration=Math.min(720,420+Math.abs(distance)*.045)
    let began:number|undefined
    const step=(now:number)=>{
      if(disposed||request!==positionSequence)return
      began??=now
      const t=Math.min(1,(now-began)/duration)
      const eased=1-Math.pow(1-t,4)
      window.scrollTo({top:start+distance*eased,behavior:'instant'})
      if(t<1)scrollFrame=requestAnimationFrame(step);else finish()
    }
    scrollFrame=requestAnimationFrame(step)
  }
  function interruptPosition(event:Event){
    if(event instanceof KeyboardEvent&&!['ArrowUp','ArrowDown','PageUp','PageDown','Home','End',' '].includes(event.key))return
    if(event instanceof KeyboardEvent&&event.target instanceof HTMLElement&&event.target.closest('input,textarea,select,[contenteditable="true"]'))return
    if(positioning.value)cancelPosition()
  }
  async function load(reset=true){
    if(!reset&&(loadingMore.value||loading.value||!nextCursor.value))return
    const request=++sequence
    controller?.abort();controller=new AbortController();error.value=''
    if(reset){loading.value=true;loadingMore.value=false;posts.value=[];nextCursor.value=null}
    else loadingMore.value=true
    try{
      const page=await fetchTimeline(period.value,reset?null:nextCursor.value,controller.signal)
      if(request!==sequence||disposed)return
      if(!reset&&revision.value!==page.revision){await load(true);return}
      if(revision.value&&revision.value!==page.revision){
        catalog.value=null
        if(tagPanel.value||tag.value)void ensureTags()
      }
      revision.value=page.revision;archive.value=page.archive;total.value=page.total;nextCursor.value=page.next_cursor
      batch.value=page.page_size??10
      if(reset)searchLimit.value=batch.value
      const entries=new Map((reset?[]:posts.value).map(post=>[post.slug,post]))
      for(const post of page.posts)entries.set(post.slug,post)
      posts.value=[...entries.values()]
    }catch(e:any){
      if(request!==sequence||disposed||e.name==='AbortError')return
      if(!reset&&e instanceof BlogRequestError&&e.status===409){await load(true);return}
      error.value=e.message??'时间线加载失败'
    }finally{if(request===sequence){loading.value=false;loadingMore.value=false}}
  }
  function open(slug:string){
    if(slug===articleSlug.value)return
    void router.push({name:'home',query:{...route.query,post:slug},hash:'',state:{blogFromList:!current.value}})
  }
  async function showArticle(slug:string){
    clearTimeout(searchTimer);cancelPosition()
    const request=++openSequence
    if(!current.value)listScroll=window.scrollY
    opening.value=true;error.value=''
    try{
      const post=await fetchPost(slug)
      if(request!==openSequence||disposed)return
      if(!post){error.value='文章不存在或尚未同步';return}
      current.value=post;window.scrollTo({top:0,behavior:'instant'})
    }catch(e:any){if(request===openSequence)error.value=e.message??'文章加载失败'}
    finally{if(request===openSequence)opening.value=false}
  }
  function back(){
    if(history.state?.blogFromList&&history.state?.back){router.back();return}
    void router.replace({name:'home',query:{...route.query,post:undefined},hash:''})
  }
  function showList(){++openSequence;opening.value=false;current.value=null;restoreScroll=true}
  function restoreListScroll(){
    if(current.value)window.scrollTo({top:articlePositions.get(current.value.slug)??0,behavior:'instant'})
    else if(restoreScroll){window.scrollTo({top:listScroll,behavior:'instant'});restoreScroll=false}
  }
  async function ensureSearch(){
    if(!keyword.value||searchEntries.value||searching.value)return
    searching.value=true;error.value=''
    try{searchEntries.value=(await fetchSearchIndex()).map(post=>({...post,text:searchableText(post)}))}
    catch(e:any){error.value=e.message??'搜索加载失败'}finally{searching.value=false}
  }
  function selectPeriod(value:string){
    if(validPeriod(value)&&period.value!==value)void router.push({name:'home',query:{...route.query,archive:value||undefined,post:undefined},hash:''})
  }
  function selectTag(value:string,fromArticle=false){
    if(tag.value===value&&!articleSlug.value)return
    if(value)tagPanel.value=true
    void router.push({name:'home',query:{...route.query,tag:value||undefined,
      archive:fromArticle?undefined:route.query.archive,q:fromArticle?undefined:route.query.q,post:undefined},hash:''})
  }
  function clearFilters(){
    void router.push({name:'home',query:{...route.query,archive:undefined,q:undefined,tag:undefined},hash:''})
  }
  async function more(){
    if(loadingMore.value||loading.value||searching.value)return
    if(keyword.value||tag.value)searchLimit.value+=batch.value
    else await load(false)
  }
  async function retry(){if(articleSlug.value)await showArticle(articleSlug.value);else if(keyword.value)await ensureSearch();else if(tag.value)await ensureTags();else await load(!posts.value.length)}
  async function synced(){
    searchEntries.value=null;catalog.value=null;await load(true)
    if(tagPanel.value||tag.value)await ensureTags()
    if(keyword.value)await ensureSearch()
    if(current.value)current.value=await fetchPost(current.value.slug)
  }
  function attachObserver(){
    observer?.disconnect()
    if(!sentinel.value||!hasMore.value||current.value||positioning.value||loading.value||loadingMore.value||searching.value||error.value)return
    observer=new IntersectionObserver(entries=>{
      if(entries.some(entry=>entry.isIntersecting)&&!error.value)void more()
    },{rootMargin:'0px 0px 180px 0px'})
    observer.observe(sentinel.value)
  }
  function setSentinel(element:unknown){sentinel.value=element instanceof HTMLElement?element:undefined}
  function setTimeline(element:unknown){timeline.value=element instanceof HTMLElement?element:undefined}
  watch([sentinel,hasMore,nextCursor,searchLimit,current,positioning,loading,loadingMore,searching,error],()=>{void nextTick(attachObserver)},{flush:'post'})
  let searchRequest:Promise<void>|undefined
  async function navigateResults(request:number){
    if(tag.value)await ensureTags()
    if(keyword.value){
      // Reuse an in-flight index request, including rapid date/search changes.
      searchRequest??=ensureSearch().finally(()=>{searchRequest=undefined})
      await searchRequest
    }else if(!tag.value)await load(true)
    await positionResults(request)
  }
  watch([keyword,period,tag],([nextKeyword,nextPeriod,nextTag],[oldKeyword,oldPeriod,oldTag])=>{
    if(!mounted)return
    const request=beginPosition()
    searchLimit.value=batch.value
    error.value=''
    // A short pause lets a word settle before moving the viewport.
    if(nextKeyword!==oldKeyword&&nextPeriod===oldPeriod&&nextTag===oldTag)searchTimer=setTimeout(()=>{void navigateResults(request)},180)
    else void navigateResults(request)
  })
  watch(articleSlug,(slug,previous)=>{
    if(!mounted)return
    if(previous&&current.value?.slug===previous)articlePositions.set(previous,window.scrollY)
    if(slug)void showArticle(slug);else showList()
  })
  onMounted(async()=>{
    window.addEventListener('wheel',interruptPosition,{passive:true})
    window.addEventListener('touchstart',interruptPosition,{passive:true})
    window.addEventListener('keydown',interruptPosition)
    // Validate the snapshot revision before opening a locally cached article.
    await load(true)
    if(disposed)return
    try{
      // Keep previously shared hash links working without creating a fake back entry.
      if(route.hash&&!articleSlug.value){
        const slug=decodeURIComponent(route.hash.slice(1))
        if(slug)await router.replace({name:'home',query:{...route.query,post:slug},hash:''})
      }
      mounted=true
      if(tag.value){tagPanel.value=true;void ensureTags()}
      if(articleSlug.value)await showArticle(articleSlug.value)
      else if(keyword.value)await ensureSearch()
    }catch{mounted=true;error.value='文章地址无效'}
  })
  onBeforeUnmount(()=>{
    disposed=true;clearTimeout(searchTimer);cancelPosition();controller?.abort();observer?.disconnect()
    window.removeEventListener('wheel',interruptPosition)
    window.removeEventListener('touchstart',interruptPosition)
    window.removeEventListener('keydown',interruptPosition)
  })
  return {loading,loadingMore,opening,error,current,query,searching,searchEntries,setSentinel,keyword,setTimeline,positionHeight,positioning,period,archiveTotal,archiveYears,visiblePosts,resultTotal,hasMore,dayGroups,rendered,open,back,restoreListScroll,selectPeriod,tag,tagPanel,tags,tagsLoading,tagsError,ensureTags,toggleTags,selectTag,clearFilters,more,retry,synced}
}
