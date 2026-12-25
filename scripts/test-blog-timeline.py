"""Read-only timeline regression. Synthetic articles exist only in the browser.

uv run --with playwright python scripts/test-blog-timeline.py [--base https://h1kari.cn]
"""
import argparse
import asyncio
import json
from collections import Counter
from pathlib import Path
from urllib.parse import parse_qs, urlsplit
from playwright.async_api import async_playwright

POSTS=[]
for date,count in [('2026-11-04',11),('2026-11-03',7),('2026-10-12',6),('2025-11-29',16)]:
    for i in range(count):
        slug=f'{date}-post-{i:02}'
        POSTS.append({'slug':slug,'title':f'文章 {date} · {i:02}','date':date,'tags':['WriteUp'],'url':f'https://0721.es/posts/{date.replace("-","/")}/post-{i:02}.html','body':'search-only-needle' if len(POSTS)==39 else 'normal body'})
POSTS[-1]['body']+='\n\n'+('A paragraph for checking the restored reading position.\n\n'*80)
POSTS[-1]['tags'].append('较早文章')
DATES=Counter(post['date'] for post in POSTS)
ARCHIVE=[{'period':period,'count':count,'days':[{'period':day,'count':n} for day,n in DATES.items() if day.startswith(period)]} for period,count in [('2026-11',18),('2026-10',6),('2025-11',16)]]


async def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--base',default='http://127.0.0.1:8082')
    args=parser.parse_args()
    output=Path('/tmp/blog-timeline-check');output.mkdir(exist_ok=True)
    errors=[]
    async with async_playwright() as p:
        browser=await p.chromium.launch(executable_path='/opt/google/chrome/chrome',headless=True,args=['--no-sandbox'])
        real=await browser.new_context(viewport={'width':1440,'height':1000})
        page=await real.new_page()
        page.on('pageerror',lambda e:errors.append(str(e)))
        response=await real.request.get(args.base+'/api/blog/timeline?limit=1')
        assert response.ok,'timeline endpoint unavailable'
        data=await response.json()
        assert len(data['posts'])==1 and data['total']>=2
        assert 'body' not in data['posts'][0], 'timeline must only load metadata'
        seen=[];cursor=None
        while True:
            params={'limit':'2'}
            if cursor:params['cursor']=cursor
            response=await real.request.get(args.base+'/api/blog/timeline',params=params)
            assert response.ok
            chunk=await response.json();assert len(chunk['posts'])<=2
            seen.extend(chunk['posts']);cursor=chunk['next_cursor']
            if not cursor:break
        assert len(seen)==data['total'] and len({p['slug'] for p in seen})==data['total']
        wanted=next((post for post in seen if 'BUUCTF' in post['title']),None)
        if wanted:
            assert wanted['url']=='https://0721.es/posts/2026/11/04/BUUCTF-%E7%89%B9%E6%AE%8A%E7%9A%84BASE64.html'
            await page.goto(args.base+'/#'+wanted['slug'])
            await page.locator('.post-detail').wait_for()
            assert await page.get_by_role('link',name='阅读原文 ↗').get_attribute('href')==wanted['url']
        for bad in ['limit=0','limit=101','period=2026-13','period=2026-02-29','period=2026-11-31','cursor=broken']:
            assert (await real.request.get(args.base+'/api/blog/timeline?'+bad)).status==400
        for month in data['archive']:
            assert sum(day['count'] for day in month['days'])==month['count']
            for day in month['days']:
                response=await real.request.get(args.base+'/api/blog/timeline',params={'period':day['period'],'limit':'100'})
                daily=await response.json()
                assert daily['total']==day['count']
                assert all(post['date']==day['period'] for post in daily['posts'])
        await page.goto(args.base)
        await page.locator('.post-item').first.wait_for()
        filters=page.get_by_role('complementary',name='筛选')
        assert await filters.get_by_role('searchbox',name='搜索文章').count()==1
        assert await filters.get_by_role('navigation',name='文章时间索引').count()==1
        timeline=page.get_by_role('region',name='文章列表')
        assert (await filters.bounding_box())['x']>(await timeline.bounding_box())['x']
        await page.screenshot(path=str(output/'live-timeline.png'),animations='disabled',full_page=True)
        for width in [1440,768,390,320]:
            await page.set_viewport_size({'width':width,'height':900})
            assert await page.evaluate('document.documentElement.scrollWidth<=innerWidth'),f'real overflow {width}'
        assert (await filters.bounding_box())['y']<(await timeline.bounding_box())['y']
        await page.screenshot(path=str(output/'live-mobile.png'),animations='disabled',full_page=True)
        await real.close()

        context=await browser.new_context(viewport={'width':1440,'height':800})
        page=await context.new_page();requests=[];fail_next=False;conflict_next=False;rev='fixture-v1';configured_size=10
        await context.add_init_script("localStorage.setItem('blog-page-size','99')")
        page.on('pageerror',lambda e:errors.append(str(e)))
        async def intercept(route):
            nonlocal fail_next,conflict_next,rev
            url=urlsplit(route.request.url);params=parse_qs(url.query)
            if url.path.endswith('/timeline'):
                assert 'limit' not in params, 'public UI must follow the administrator setting'
                limit=configured_size;period=params.get('period',[''])[0]
                offset=int(params.get('cursor',['0'])[0]);requests.append((limit,period,offset))
                if offset and conflict_next:
                    conflict_next=False;rev='fixture-v2'
                    await route.fulfill(status=409,json={'message':'文章列表已更新，请刷新时间线'});return
                if offset and fail_next:
                    fail_next=False
                    await route.fulfill(status=503,json={'message':'test transient error'});return
                if period=='2025':await asyncio.sleep(.25)
                matches=[post for post in POSTS if post['date'].startswith(period)]
                chunk=matches[offset:offset+limit]
                await route.fulfill(json={'revision':rev,'page_size':configured_size,'posts':[{k:v for k,v in post.items() if k!='body'} for post in chunk],'archive':ARCHIVE,'total':len(matches),'next_cursor':str(offset+len(chunk)) if offset+len(chunk)<len(matches) else None})
            elif url.path.endswith('/search-index'):
                requests.append(('search',))
                await route.fulfill(json={'revision':rev,'posts':POSTS})
            elif url.path.endswith('/posts'):
                requests.append(('catalog',))
                await route.fulfill(headers={'x-blog-revision':rev},json=[{k:v for k,v in post.items() if k!='body'} for post in POSTS])
            elif url.path.endswith('/comments'):
                await route.fulfill(json=[])
            elif '/posts/' in url.path:
                from urllib.parse import unquote
                slug=unquote(url.path.rsplit('/',1)[-1]);post=next(post for post in POSTS if post['slug']==slug)
                await route.fulfill(json=post)
            else:await route.continue_()
        await context.route('**/api/blog/**',intercept)
        await page.goto(args.base)
        await page.wait_for_function('document.querySelectorAll(".post-item").length===10')
        assert requests==[(10,'',0)],requests
        assert await page.locator('.timeline-toolbar,.timeline-scope,.archive-panel summary').count()==0
        assert await page.get_by_role('spinbutton').count()==0
        assert not await page.get_by_role('button',name='2026 年 11 月',exact=True).is_visible()
        assert await page.locator('.archive-index').evaluate('(e)=>getComputedStyle(e).overflowY==="visible"')
        await page.screenshot(path=str(output/'fixture-desktop.png'),animations='disabled',full_page=True)
        for count in [20,30,40]:
            await page.evaluate('window.scrollTo(0,document.body.scrollHeight)')
            await page.wait_for_function('(n)=>document.querySelectorAll(".post-item").length>=n',arg=count)
        slugs=await page.locator('.post-item h3').all_text_contents()
        assert len(slugs)==40 and len(set(slugs))==40
        assert await page.locator('.timeline-day').count()==4
        assert await page.locator('.timeline-day-heading time').all_text_contents()==['2026 年 11 月 4 日','2026 年 11 月 3 日','2026 年 10 月 12 日','2025 年 11 月 29 日']
        assert all(request[0]<=10 for request in requests)
        await page.locator('.post-item').last.click()
        await page.locator('.post-detail').wait_for()
        assert 'post=2025-11-29-post-15' in page.url and '#' not in page.url
        await page.wait_for_timeout(500)
        await page.evaluate('window.scrollTo(0,600)')
        await page.go_back()
        await page.wait_for_timeout(500)
        assert await page.locator('.post-item').count()==40
        assert await page.evaluate('scrollY>500'), 'reading position was lost'
        await page.go_forward();await page.locator('.post-detail').wait_for()
        await page.wait_for_timeout(500)
        assert abs(await page.evaluate('scrollY')-600)<4, 'article reading position was lost on forward'
        assert 'post=2025-11-29-post-15' in page.url
        await page.get_by_role('button',name='返回时间线',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===40')
        await page.wait_for_timeout(500)

        await page.evaluate("window.scrollSamples=[];window.addEventListener('scroll',()=>scrollSamples.push(scrollY))")
        await page.locator('.archive-year-label').filter(has_text='2025').click()
        await page.locator('.archive-year-label').filter(has_text='2026').click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length>=10&&document.querySelector(".archive-year-label.active")?.textContent.includes("2026")')
        await page.wait_for_function('!document.querySelector(".is-positioning")')
        samples=await page.evaluate('scrollSamples')
        assert len(set(round(n) for n in samples))>=6, f'date positioning jumped instead of animating: {samples}'
        assert await page.evaluate('Math.abs(document.querySelector(".blog-list-section").getBoundingClientRect().top-24)<3')
        assert await page.locator('.post-item time').evaluate_all('(els)=>els.every(e=>e.dateTime.startsWith("2026"))'), 'stale year response won the race'
        await page.get_by_role('button',name='展开 2026 年 11 月',exact=True).click()
        assert 'archive=2026' in page.url
        await page.get_by_role('button',name='2026 年 11 月 3 日',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===7&&!document.querySelector(".is-positioning")')
        assert 'archive=2026-11-03' in page.url
        assert await page.locator('.timeline-day').count()==1
        assert await page.locator('.post-item time').evaluate_all('(els)=>els.every(e=>e.dateTime==="2026-11-03")')
        await page.go_back()
        await page.wait_for_function('document.querySelector(".archive-year-label.active")?.textContent.includes("2026")&&!document.querySelector(".is-positioning")')
        await page.get_by_role('button',name='2026 年 10 月',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===6')
        assert 'archive=2026-10' in page.url
        before=len(requests)
        await page.locator('.post-item').first.click();await page.locator('.post-detail').wait_for()
        await page.get_by_role('button',name='返回时间线',exact=True).click()
        await page.locator('.post-item').first.wait_for()
        assert len(requests)==before,'returning to the list fetched again'

        await page.locator('.archive-all').click()
        await page.wait_for_function('!document.querySelector(".is-positioning")')
        configured_size=3
        await page.reload();await page.locator('.post-item').first.wait_for()
        assert requests[-1][0]==3
        assert (await page.locator('.post-item').count())%3==0
        assert await page.get_by_role('spinbutton').count()==0
        search=page.get_by_role('searchbox',name='搜索文章')
        # Search from deep in the list without focus auto-scrolling.
        configured_size=10
        await page.reload();await page.locator('.post-item').first.wait_for()
        for count in [20,30,40]:
            await page.evaluate('window.scrollTo(0,document.body.scrollHeight)')
            await page.wait_for_function('(n)=>document.querySelectorAll(".post-item").length>=n',arg=count)
        await page.evaluate("window.scrollSamples=[];window.addEventListener('scroll',()=>scrollSamples.push(scrollY));const input=document.querySelector('.blog-search input');input.value='search-only-needle';input.dispatchEvent(new Event('input',{bubbles:true}))")
        await page.wait_for_function('document.querySelectorAll(".post-item").length===1&&!document.querySelector(".is-positioning")')
        samples=await page.evaluate('scrollSamples')
        assert len(set(round(n) for n in samples))>=6, 'search positioning did not animate'
        assert all(b<=a+2 for a,b in zip(samples,samples[1:])), f'search animation jumped backwards: {samples}'
        assert await page.evaluate('''() => {
            const top=document.querySelector('.blog-list-section').getBoundingClientRect().top+scrollY;
            const target=Math.min(Math.max(0,top-24),document.documentElement.scrollHeight-innerHeight);
            return Math.abs(scrollY-target)<3;
        }''')
        await search.fill('')
        await page.wait_for_function('document.querySelectorAll(".post-item").length===10&&!document.querySelector(".is-positioning")')
        await search.fill('search-only-needle')
        await page.wait_for_function('document.querySelectorAll(".post-item").length===1')
        assert '2025-11-29' in (await page.locator('.post-item time').get_attribute('datetime'))
        await search.fill('normal body');await page.wait_for_timeout(200)
        assert sum(r[0]=='search' for r in requests)==1
        await search.fill('')
        await page.wait_for_function('document.querySelectorAll(".post-item").length===10&&!document.querySelector(".is-positioning")')
        fail_next=True
        await page.evaluate('window.scrollTo(0,document.body.scrollHeight)')
        await page.get_by_role('alert').wait_for()
        assert await page.locator('.post-item').count()==10
        request_count=len(requests);await page.wait_for_timeout(350)
        assert len(requests)==request_count,'failed pagination retried in a loop'
        await page.get_by_role('button',name='重试',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length>=20')
        await page.evaluate('window.scrollTo(0,0)');await page.reload()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===10')
        conflict_next=True
        await page.evaluate('window.scrollTo(0,document.body.scrollHeight)')
        await page.wait_for_function('document.querySelectorAll(".post-item").length>=10')
        await page.wait_for_timeout(500)
        assert rev=='fixture-v2'
        assert await page.get_by_role('alert').count()==0
        for width in [1440,768,390,320]:
            await page.set_viewport_size({'width':width,'height':900})
            assert await page.evaluate('document.documentElement.scrollWidth<=innerWidth'),f'fixture overflow {width}'
        await page.get_by_role('button',name='展开 2025 年',exact=True).click()
        assert 'archive=' not in page.url
        await page.get_by_role('button',name='2025 年 11 月',exact=True).click()
        await page.wait_for_function('document.querySelector(".archive-months .active")?.getAttribute("aria-label")==="2025 年 11 月"&&!document.querySelector(".is-positioning")')
        assert await page.locator('.post-item time').evaluate_all('(els)=>els.every(e=>e.dateTime.startsWith("2025-11"))')
        await page.emulate_media(reduced_motion='reduce')
        await page.locator('.archive-all').click()
        await page.wait_for_function('!document.querySelector(".is-positioning")')
        assert await page.locator('.timeline-days').evaluate('(e)=>getComputedStyle(e).animationName')=='none'
        await page.get_by_role('button',name='展开 2026 年',exact=True).click()
        await page.get_by_role('button',name='展开 2026 年 11 月',exact=True).click()
        await page.get_by_role('button',name='2026 年 11 月 3 日',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===7&&!document.querySelector(".is-positioning")')
        await page.reload()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===7')
        assert 'archive=2026-11-03' in page.url
        assert await page.get_by_role('button',name='2026 年 11 月 3 日',exact=True,pressed=True).is_visible()
        search=page.get_by_role('searchbox',name='搜索文章')
        await search.fill('normal body')
        await page.wait_for_function('document.querySelectorAll(".post-item").length===7&&!document.querySelector(".is-positioning")')
        assert await page.locator('.post-item time').evaluate_all('(els)=>els.every(e=>e.dateTime==="2026-11-03")')
        # Direct links have a safe in-site return even without a list entry.
        await page.goto(args.base+'/?post=2026-11-03-post-00&archive=2026-11-03')
        await page.locator('.post-detail').wait_for()
        await page.get_by_role('button',name='返回时间线',exact=True).click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===7')
        assert 'post=' not in page.url and 'archive=2026-11-03' in page.url
        filters=page.get_by_role('complementary',name='筛选')
        await filters.get_by_role('button',name='标签',exact=True).click()
        panel=filters.get_by_role('region',name='全部标签')
        await panel.get_by_role('button',name='WriteUp 40').wait_for()
        assert await panel.locator('.tag-chip span').all_text_contents()==['WriteUp','较早文章']
        await panel.get_by_role('button',name='较早文章 1').click()
        await page.get_by_text('没有匹配的文章',exact=True).wait_for()
        assert 'tag=' in page.url and 'archive=2026-11-03' in page.url
        await page.get_by_role('button',name='清除日期：2026 年 11 月 3 日').click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length===1')
        assert 'tag=' in page.url and 'archive=' not in page.url
        assert await page.locator('.post-item h3').inner_text()=='文章 2025-11-29 · 15'
        await page.reload()
        await panel.get_by_role('button',name='较早文章 1',pressed=True).wait_for()
        await page.locator('.post-item').first.click()
        await page.locator('.post-detail').get_by_role('button',name='较早文章').click()
        await page.locator('.post-item').first.wait_for()
        assert 'tag=' in page.url and 'post=' not in page.url
        await page.get_by_role('button',name='清除标签：较早文章').click()
        await page.wait_for_function('document.querySelectorAll(".post-item").length>=10')
        assert 'tag=' not in page.url
        await panel.get_by_role('button',name='较早文章 1').click()
        await page.get_by_role('searchbox',name='搜索文章').fill('search-only-needle')
        await page.wait_for_function('document.querySelectorAll(".post-item").length===1&&!document.querySelector(".is-positioning")')
        assert 'tag=' in page.url and 'q=search-only-needle' in page.url
        await page.get_by_role('button',name='清除关键词').click()
        await page.wait_for_function('!new URLSearchParams(location.search).has("q")&&new URLSearchParams(location.search).has("tag")')
        await filters.get_by_role('searchbox',name='搜索文章').fill('search-only-needle')
        await page.wait_for_function('new URLSearchParams(location.search).has("q")')
        await filters.get_by_role('button',name='清除全部').click()
        await page.wait_for_function('!location.search&&document.querySelectorAll(".post-item").length>=10')
        assert not errors,errors
        print(json.dumps({'canonical_url':bool(wanted),'real_posts':data['total'],'synthetic_posts':40,'cursor_limit':True,'infinite_scroll':True,'daily_index':True,'article_back_forward':True,'direct_link_return':True,'admin_batch_setting':True,'minimal_ui':True,'smooth_date_and_search_positioning':True,'reduced_motion':True,'full_text_search':True,'retry_and_revision_recovery':True,'browser_errors':errors},ensure_ascii=False))
        await context.close();await browser.close()


asyncio.run(main())
