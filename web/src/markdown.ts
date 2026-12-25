import { Marked, type Tokens } from 'marked'
import DOMPurify from 'dompurify'
import katex from 'katex'
import hljs from 'highlight.js/lib/core'
import python from 'highlight.js/lib/languages/python'
import javascript from 'highlight.js/lib/languages/javascript'
import typescript from 'highlight.js/lib/languages/typescript'
import bash from 'highlight.js/lib/languages/bash'
import cpp from 'highlight.js/lib/languages/cpp'
import rust from 'highlight.js/lib/languages/rust'
import x86asm from 'highlight.js/lib/languages/x86asm'
import json from 'highlight.js/lib/languages/json'
import yaml from 'highlight.js/lib/languages/yaml'
import css from 'highlight.js/lib/languages/css'
import xml from 'highlight.js/lib/languages/xml'
import 'katex/dist/katex.min.css'

for (const [name, language] of Object.entries({python,javascript,typescript,bash,cpp,rust,x86asm,json,yaml,css,xml})) {
  hljs.registerLanguage(name, language)
}
const escape = (value:string) => value.replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!))
type MathToken = {type:string;raw:string;text:string;display:boolean}
const math = (token:MathToken) => `<span class="markdown-math" data-formula="${escape(token.text)}" data-display="${token.display?'block':'inline'}"></span>`
// Tokenize math before Markdown consumes backslashes/underscores. Fenced and
// inline code remain opaque tokens and are never passed through a math regex.
const markdown = new Marked({
  gfm:true,
  extensions:[{
    name:'blockMath', level:'block',
    start(src:string){return src.search(/(?:^|\n)[ \t]*(?:\$\$|\\\[)/)},
    tokenizer(src:string){
      const match=/^(?:\$\$([\s\S]+?)\$\$|\\\[([\s\S]+?)\\\])[ \t]*(?:\n|$)/.exec(src)
      if(match)return {type:'blockMath',raw:match[0],text:(match[1]??match[2]??'').trim(),display:true}
    },
    renderer(token){return math(token as MathToken)+'\n'},
  },{
    name:'inlineMath', level:'inline',
    start(src:string){return src.search(/\$|\\\(/)},
    tokenizer(src:string){
      const match=/^(?:\$\$([^\n]+?)\$\$|\\\(([^\n]+?)\\\)|\$(?![\s$])((?:\\.|[^$\n\\])+?)(?<!\s)\$(?!\d))/.exec(src)
      if(match)return {type:'inlineMath',raw:match[0],text:match[1]??match[2]??match[3]??'',display:!!match[1]}
    },
    renderer(token){return math(token as MathToken)},
  }],
  renderer:{
    code({text,lang}:Tokens.Code){
      const requested=(lang??'').trim().split(/\s+/)[0]?.toLowerCase()??''
      const language=hljs.getLanguage(requested)?requested:''
      // Unlabelled reverse-engineering snippets can be either Python or ASM:
      // preserve them verbatim instead of guessing the language incorrectly.
      const body=language?hljs.highlight(text,{language,ignoreIllegals:true}).value:escape(text)
      const label=/^[\w+#.-]{1,32}$/.test(requested)?requested:''
      return `<pre${label?` data-language="${escape(label)}"`:''}><code class="hljs${language?` language-${escape(language)}`:''}">${body}</code></pre>\n`
    },
  },
})

export function markdownDocument(source:string):Document {
  const safe=DOMPurify.sanitize(markdown.parse(source,{async:false}) as string, {
    USE_PROFILES:{html:true},
    FORBID_TAGS:['style','iframe','object','embed','form','input','button','video','audio'],
    FORBID_ATTR:['style','align'],
  })
  const doc=new DOMParser().parseFromString(safe,'text/html')
  // Sanitize article HTML before inserting trusted, locally generated KaTeX
  // layout. An article cannot disguise authored positioning CSS as math CSS.
  doc.querySelectorAll('.markdown-math[data-formula]').forEach(el=>{
    el.innerHTML=katex.renderToString(el.getAttribute('data-formula')??'', {
      displayMode:el.getAttribute('data-display')==='block',
      throwOnError:false,trust:false,strict:'ignore',maxExpand:1000,maxSize:20,
      output:'htmlAndMathml',errorColor:'#ffb4ab',
    })
    el.removeAttribute('data-formula');el.removeAttribute('data-display')
  })
  doc.querySelectorAll('table').forEach(table=>{
    const wrapper=doc.createElement('div');wrapper.className='markdown-table'
    wrapper.tabIndex=0;wrapper.setAttribute('role','region');wrapper.setAttribute('aria-label','表格，支持横向滚动')
    table.replaceWith(wrapper);wrapper.append(table)
  })
  return doc
}

const languageLabels:Record<string,string>={
  py:'Python',python:'Python',js:'JavaScript',javascript:'JavaScript',ts:'TypeScript',typescript:'TypeScript',
  sh:'Shell',bash:'Bash',shell:'Shell',cpp:'C++',c:'C',rust:'Rust',x86asm:'Assembly',asm:'Assembly',
  html:'HTML',xml:'XML',yaml:'YAML',yml:'YAML',json:'JSON',css:'CSS',text:'纯文本',plaintext:'纯文本',
}

// Build reader controls from DOM nodes only after article markup is sanitized.
export function addCodeControls(doc:Document) {
  for(const pre of doc.body.querySelectorAll('pre')){
    const block=doc.createElement('div')
    block.className='markdown-code'
    const toolbar=doc.createElement('div')
    toolbar.className='markdown-code-toolbar'
    const language=doc.createElement('span')
    const declared=pre.getAttribute('data-language')?.toLowerCase()??''
    const name=/^[\w+#.-]{1,32}$/.test(declared)?declared:''
    language.className='markdown-code-language'
    language.textContent=(Object.hasOwn(languageLabels,name)?languageLabels[name]:name)||'纯文本'
    const actions=doc.createElement('div')
    actions.className='markdown-code-actions'
    for(const [action,label] of [['wrap','自动换行'],['copy','复制']]){
      const button=doc.createElement('button')
      button.type='button';button.dataset.codeAction=action;button.textContent=label
      if(action==='wrap')button.setAttribute('aria-pressed','false')
      if(action==='copy')button.setAttribute('aria-label','复制代码')
      actions.append(button)
    }
    toolbar.append(language,actions)
    const scroll=doc.createElement('div')
    scroll.className='markdown-code-scroll'
    scroll.tabIndex=0;scroll.setAttribute('role','region');scroll.setAttribute('aria-label','代码，支持横向滚动')
    const count=(pre.textContent??'').replace(/\n$/,'').split('\n').length
    if(count>1&&count<=2000){
      const gutter=doc.createElement('span')
      gutter.className='markdown-code-lines';gutter.setAttribute('aria-hidden','true')
      gutter.textContent=Array.from({length:count},(_,i)=>String(i+1)).join('\n')
      scroll.append(gutter)
    }
    pre.replaceWith(block)
    scroll.append(pre);block.append(toolbar,scroll)
  }
}
