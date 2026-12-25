"""Read-only browser regression: uv run --with playwright python scripts/test-blog-presentation.py.

Synthetic article bodies are intercepted in the browser, never written to the server.
"""
import argparse
import asyncio
import json
from pathlib import Path
from urllib.parse import urlencode
from playwright.async_api import async_playwright

FIXTURE = r'''Inline math: $E = mc^2$ and \(a_1 + b_2\).

$$
\int_0^1 x^2\,dx = \frac{1}{3}
$$

\[
\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}
\]

Code must stay literal: `$not_math$` and `\(literal\)`.

```python
def square(x):
    # $not_math$ and <img src=x onerror=alert(1)>
    return x ** 2
```

```
rax = rbx + 1; $not_math$
very_long_technical_identifier_without_breaks_abcdefghijklmnopqrstuvwxyz_1234567890_abcdefghijklmnopqrstuvwxyz_1234567890_abcdefghijklmnopqrstuvwxyz_1234567890
```

```unknown-language
<script>alert(1)</script>
```

<img src="1.png" width="4000" height="1200" style="float:left;width:4000px;height:10px" onerror="alert(1)" alt="first">

![second](2.png) ![third](3.png)

Text following the images must start below them.

| Column | Value |
| --- | --- |
| expression | very_long_technical_identifier_without_breaks_abcdefghijklmnopqrstuvwxyz_1234567890 |

<style>body{display:none}</style>
<a href="javascript:alert(1)">unsafe</a>
'''


async def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--base', default='http://127.0.0.1:8082')
    parser.add_argument('--fixture-only', action='store_true', help='validate synthetic article without a live article archive')
    args = parser.parse_args()
    output = Path('/tmp/blog-presentation-check')
    output.mkdir(exist_ok=True)
    errors = []
    async with async_playwright() as p:
        browser = await p.chromium.launch(executable_path='/opt/google/chrome/chrome', headless=True, args=['--no-sandbox'])
        context = await browser.new_context(viewport={'width':1440,'height':1000})
        page = await context.new_page()
        page.on('pageerror', lambda e: errors.append(str(e)))
        if not args.fixture_only:
            await page.goto(args.base)
            await page.locator('.post-item').first.wait_for()
            assert await page.get_by_role('heading', name='文章', exact=True).count() == 1
            assert await page.get_by_text('记录做过的题', exact=False).count() == 0
            assert await page.evaluate('getComputedStyle(document.documentElement).getPropertyValue("--bg").trim()') == '#1a1110'
            await page.screenshot(path=str(output/'blog-dark.png'), animations='disabled')
            catalog=await (await context.request.get(args.base+'/api/blog/posts')).json()
            dos_snake=next(post for post in catalog if 'DosSnake' in post['title'])
            await page.goto(args.base+'/?'+urlencode({'post':dos_snake['slug']}))
            await page.locator('.markdown-body img').first.wait_for()
            await page.locator('.markdown-body img').evaluate_all('(imgs)=>imgs.forEach(i=>i.loading="eager")')
            await page.wait_for_function('Array.from(document.querySelectorAll(".markdown-body img")).every(i=>i.complete&&i.naturalWidth>0)', timeout=60000)
            assert await page.locator('.markdown-body img').count() == 7
            for width in [1440,768,390,320]:
                await page.set_viewport_size({'width':width,'height':1000})
                assert await page.evaluate('document.documentElement.scrollWidth <= innerWidth'), f'article overflow at {width}'
                assert await page.locator('.markdown-body img').evaluate_all('(imgs)=>imgs.every(i=>{const r=i.getBoundingClientRect();return r.width<=innerWidth&&Math.abs(r.width/r.height-i.naturalWidth/i.naturalHeight)<.02&&getComputedStyle(i).display==="block"})')
            await page.screenshot(path=str(output/'article-mobile.png'), animations='disabled', full_page=True)
            search_requests = []
            page.on('request', lambda r: search_requests.append(r.url) if '/search-index' in r.url else None)
            await page.get_by_role('button',name='返回时间线',exact=True).click()
            search=page.get_by_role('searchbox',name='搜索文章')
            await search.fill('shift+F12')
            await page.wait_for_function('document.querySelectorAll(".post-item").length===1')
            await search.fill('xor')
            await page.wait_for_timeout(100)
            assert len(search_requests)<=1, 'typing fetched the index repeatedly'

        synthetic = await browser.new_context(viewport={'width':1440,'height':1100})
        await synthetic.grant_permissions(['clipboard-read','clipboard-write'])
        fixture_page = await synthetic.new_page()
        fixture_page.on('pageerror', lambda e: errors.append(str(e)))
        meta={'slug':'layout-test','title':'排版验证','date':'2026-11-04','tags':['Test'],'url':'https://0721.es/posts/2026/11/04/test.html'}
        async def intercept(route):
            url=route.request.url.split('?')[0]
            if url.endswith('/posts'):
                await route.fulfill(json=[meta],headers={'x-blog-revision':'presentation-test'})
            elif url.endswith('/timeline'):
                await route.fulfill(json={'revision':'presentation-test','page_size':10,'posts':[meta],'archive':[{'period':'2026-11','count':1,'days':[{'period':'2026-11-04','count':1}]}],'total':1,'next_cursor':None})
            elif url.endswith('/posts/layout-test'):
                await route.fulfill(json={**meta,'body':FIXTURE})
            else:
                await route.continue_()
        await synthetic.route('**/api/blog/**',intercept)
        await synthetic.route('https://0721.es/posts/2026/11/04/*.png',lambda route: route.fulfill(
            content_type='image/svg+xml',body='<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="1200"><rect width="100%" height="100%" fill="#322826"/></svg>'))
        await fixture_page.goto(args.base+'/#layout-test')
        await fixture_page.locator('.markdown-body .katex').first.wait_for()
        assert await fixture_page.locator('.katex').count()==4, 'math delimiters or code isolation failed'
        assert await fixture_page.locator('.katex-display').count()==2
        assert await fixture_page.locator('.hljs-keyword').count()>0, 'syntax highlighting missing'
        assert await fixture_page.locator('pre code').count()==3
        assert await fixture_page.locator('pre code').first.text_content()=='def square(x):\n    # $not_math$ and <img src=x onerror=alert(1)>\n    return x ** 2'
        assert await fixture_page.locator('.markdown-code-language').all_text_contents()==['Python','纯文本','unknown-language']
        first_block=fixture_page.locator('.markdown-code').first
        assert await first_block.locator('.markdown-code-lines').text_content()=='1\n2\n3'
        await first_block.get_by_role('button',name='复制代码').click()
        await fixture_page.get_by_text('代码已复制',exact=True).wait_for()
        assert await fixture_page.evaluate('navigator.clipboard.readText()')==await first_block.locator('pre code').text_content()
        await fixture_page.set_viewport_size({'width':320,'height':900})
        long_block=fixture_page.locator('.markdown-code').nth(1)
        scroll=long_block.locator('.markdown-code-scroll')
        assert await scroll.evaluate('(e)=>e.scrollWidth>e.clientWidth')
        await long_block.get_by_role('button',name='自动换行',pressed=False).click()
        assert await long_block.get_by_role('button',name='自动换行',pressed=True).count()==1
        assert await scroll.evaluate('(e)=>e.scrollWidth===e.clientWidth')
        await long_block.get_by_role('button',name='自动换行',pressed=True).click()
        assert await scroll.evaluate('(e)=>e.scrollWidth>e.clientWidth')
        await fixture_page.set_viewport_size({'width':1440,'height':1100})
        assert await fixture_page.locator('.markdown-body script,.markdown-body style,.markdown-body [onerror],.markdown-body a[href^="javascript:"]').count()==0
        assert await fixture_page.locator('.markdown-body img[style]').count()==0
        assert await fixture_page.locator('.markdown-body img').count()==3
        assert await fixture_page.locator('.markdown-table').count()==1
        await fixture_page.locator('.markdown-body img').evaluate_all('(imgs)=>imgs.forEach(i=>i.loading="eager")')
        await fixture_page.wait_for_function('Array.from(document.querySelectorAll(".markdown-body img")).every(i=>i.complete&&i.naturalWidth>0)',timeout=60000)
        await fixture_page.evaluate('document.fonts.ready')
        assert await fixture_page.evaluate('document.fonts.check("16px KaTeX_Main")'), 'bundled math font unavailable'
        for width in [1440,768,390,320]:
            await fixture_page.set_viewport_size({'width':width,'height':1100})
            assert await fixture_page.evaluate('document.documentElement.scrollWidth <= innerWidth'), f'fixture overflow at {width}'
            boxes=await fixture_page.locator('.markdown-body img').evaluate_all('(imgs)=>imgs.map(i=>{const r=i.getBoundingClientRect();return {top:r.top,bottom:r.bottom}})')
            assert all(boxes[i]['top']>=boxes[i-1]['bottom'] for i in range(1,len(boxes))), 'images overlap or sit side by side'
        await fixture_page.set_viewport_size({'width':1440,'height':1100})
        await fixture_page.screenshot(path=str(output/'math-code.png'),animations='disabled',full_page=True)
        await synthetic.close()

        assert not errors, errors
        print(json.dumps({'real_page_checked':not args.fixture_only,'real_images':0 if args.fixture_only else 7,'math_cases':4,'code_isolation':True,'code_copy_and_wrap':True,'responsive_widths':[1440,768,390,320],'browser_errors':errors},ensure_ascii=False))
        await context.close()
        await browser.close()


asyncio.run(main())
