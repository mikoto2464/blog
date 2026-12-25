import {tracked} from './ui/progress'
import { addCodeControls, markdownDocument } from './markdown'

export interface PostMeta { slug:string; title:string; date:string; tags:string[]; url:string }
export interface Post extends PostMeta { body:string }
export interface ArchiveDay {period:string;count:number}
export interface ArchiveMonth {period:string;count:number;days:ArchiveDay[]}
export interface TimelinePage {revision:string;page_size:number;posts:PostMeta[];archive:ArchiveMonth[];total:number;next_cursor:string|null}
export class BlogRequestError extends Error {
  status:number
  constructor(message:string,status:number){super(message);this.status=status}
}
type Cache = {revision:string;list:PostMeta[];posts:Record<string,Post>;index?:Post[]}
const STORAGE='blog-snapshot-v1'
let saved:Cache={revision:'',list:[],posts:{}}
try {
  const value=JSON.parse(localStorage.getItem(STORAGE)??'null')
  if(value&&typeof value.revision==='string'&&Array.isArray(value.list)&&value.posts) saved=value
} catch {}
let listing:Promise<PostMeta[]>|null=null
let indexRequest:Promise<Post[]>|null=null
const opening=new Map<string,Promise<Post|null>>()
function persist(){try{localStorage.setItem(STORAGE,JSON.stringify(saved))}catch{}}
export async function fetchTimeline(period='',cursor:string|null=null,signal?:AbortSignal):Promise<TimelinePage>{
  const params=new URLSearchParams()
  if(period)params.set('period',period)
  if(cursor)params.set('cursor',cursor)
  const response=await fetch(`/api/blog/timeline?${params}`,{headers:{Accept:'application/json'},cache:'no-store',signal})
  if(!response.ok){
    const data=await response.json().catch(()=>null)
    throw new BlogRequestError(data?.message??'时间线加载失败，请重试',response.status)
  }
  const page=await response.json() as TimelinePage
  if(!Array.isArray(page.posts)||!Array.isArray(page.archive))throw new Error('文章列表无效')
  if(saved.revision!==page.revision){
    saved={revision:page.revision,list:[],posts:{}}
    listing=null
  }
  const entries=new Map(saved.list.map(post=>[post.slug,post]))
  for(const post of page.posts)entries.set(post.slug,post)
  saved.list=[...entries.values()];persist()
  return page
}
export function invalidateBlogCache(){
  saved={revision:'',list:[],posts:{}};listing=null;indexRequest=null;opening.clear()
  try{localStorage.removeItem(STORAGE)}catch{}
}
export async function fetchPostList(force=false):Promise<PostMeta[]> {
  if(force)invalidateBlogCache()
  if(listing)return listing
  listing=(async()=>{
    const response=await fetch('/api/blog/posts',{headers:{Accept:'application/json'},cache:'no-store'})
    if(!response.ok)throw new Error('文章列表加载失败')
    const list=await response.json() as PostMeta[]
    if(!Array.isArray(list))throw new Error('文章列表无效')
    const revision=response.headers.get('x-blog-revision')??''
    if(saved.revision!==revision)saved={revision,list,posts:{}}
    else saved.list=list
    persist();return list
  })().catch(error=>{listing=null;throw error})
  return listing
}
export async function fetchPost(slug:string):Promise<Post|null>{
  if(saved.posts[slug])return saved.posts[slug]
  if(opening.has(slug))return opening.get(slug)!
  const request=(async()=>{
    const response=await tracked(()=>fetch(`/api/blog/posts/${encodeURIComponent(slug)}`,{headers:{Accept:'application/json'}}))
    if(response.status===404)return null
    if(!response.ok)throw new Error('文章加载失败，请重试')
    const post=await response.json() as Post
    saved.posts[slug]=post;persist();return post
  })().finally(()=>opening.delete(slug))
  opening.set(slug,request);return request
}
export async function fetchSearchIndex():Promise<Post[]>{
  if(saved.index)return saved.index
  if(indexRequest)return indexRequest
  indexRequest=(async()=>{
    const response=await fetch('/api/blog/search-index',{headers:{Accept:'application/json'}})
    if(!response.ok)throw new Error('搜索数据加载失败，请重试')
    const data=await response.json() as {revision:string;posts:Post[]}
    if(data.revision!==saved.revision)saved={revision:data.revision,list:data.posts.map(({body,...meta})=>meta),posts:{}}
    saved.index=data.posts
    for(const post of data.posts)saved.posts[post.slug]=post
    persist();return data.posts
  })().finally(()=>{indexRequest=null})
  return indexRequest
}

// Relative images in Jekyll posts resolve against /posts/YYYY/MM/DD/title.html,
// not the blog's root. Normalize the old Pages hostname to its CNAME too.
export function blogResourceUrl(value:string,postUrl:string):string {
  if(value.startsWith('#'))return value
  try {
    const url=new URL(value,postUrl)
    if(url.hostname==='mikoto2464.github.io')url.hostname='0721.es'
    return ['http:','https:','mailto:','tel:'].includes(url.protocol)?url.href:''
  }catch{return ''}
}
export function renderMarkdown(md:string,postUrl='https://0721.es/',enhanced=true):string {
  const doc=markdownDocument(md)
  doc.querySelectorAll('script,iframe,object,embed,base,meta,link').forEach(el=>el.remove())
  for(const el of doc.body.querySelectorAll('*')){
    for(const attr of [...el.attributes])if(attr.name.toLowerCase().startsWith('on'))el.removeAttribute(attr.name)
  }
  for(const el of doc.querySelectorAll('img[src],a[href],source[src]')){
    const attr=el.tagName==='A'?'href':'src'
    const url=blogResourceUrl(el.getAttribute(attr)??'',postUrl)
    if(url)el.setAttribute(attr,url);else el.removeAttribute(attr)
  }
  for(const el of doc.querySelectorAll('img[srcset],source[srcset]')){
    const sources=(el.getAttribute('srcset')??'').split(',').map(source=>{
      const [url,...descriptor]=source.trim().split(/\s+/)
      const resolved=blogResourceUrl(url??'',postUrl)
      return resolved?[resolved,...descriptor].join(' '):''
    }).filter(Boolean)
    if(sources.length)el.setAttribute('srcset',sources.join(', '));else el.removeAttribute('srcset')
  }
  for(const image of doc.images){image.loading='lazy';image.decoding='async'}
  if(enhanced)addCodeControls(doc)
  return doc.body.innerHTML
}
export function searchableText(post:Post):string {
  const doc=new DOMParser().parseFromString(renderMarkdown(post.body,post.url,false),'text/html')
  return (doc.body.textContent??'').replace(/\s+/g,' ').trim()
}
export function highlightParts(text:string,query:string):{text:string;match:boolean}[]{
  if(!query)return [{text,match:false}]
  const result=[];const lower=text.toLowerCase(),needle=query.toLowerCase()
  let cursor=0,at=lower.indexOf(needle)
  while(at>=0){
    if(at>cursor)result.push({text:text.slice(cursor,at),match:false})
    result.push({text:text.slice(at,at+query.length),match:true})
    cursor=at+query.length;at=lower.indexOf(needle,cursor)
  }
  if(cursor<text.length)result.push({text:text.slice(cursor),match:false})
  return result
}
