# 博客

## 启动与审核

在仓库根目录构建并启动：

```bash
(cd web && npm ci && npm run build)
cargo build --release
target/release/blog --database blog-data/blog.sqlite serve --listen 127.0.0.1:8082 --web web/dist
```

公开博客使用 HTTPS 域名反代到 `127.0.0.1:8082`。进程只需要 `web/dist` 和可写的博客数据目录。本机 HTTP 验证时可在 `serve` 后加 `--allow-http-cookies`；正式运行保留默认 Secure Cookie。博客开放普通读者注册，无邀请码；账号只用于发表评论和申请友链。评论和友链只有审核通过后才公开。

博客管理员通过本机 `blog --database blog-data/blog.sqlite set-admin <用户名>` 建立或重设；请通过管道传入一行密码，勿把密码作为命令参数。普通账号不会因同名而被提升。使用博客账号登录后可通过「管理」审核友链和评论、同步文章。同步是从现有文章来源更新快照，不会编辑源文档。

```bash
blog --database blog-data/blog.sqlite pending comment
blog --database blog-data/blog.sqlite pending link
blog --database blog-data/blog.sqlite moderate comment 1 approve
blog --database blog-data/blog.sqlite moderate link 2 reject
```

`/guestbook` 不需要登录，不请求昵称或联系方式。留言提交后立即公开，以纯文本呈现，每条最多 1000 字。应用的留言记录不含账号、Cookie 或 IP；防刷采用全站提交频率限制，并拒绝短时间内重复提交。管理员登录后可直接在留言板删除留言，删除会清除正文并从公开列表移除；记录保留 ID 和原时间用于分页和防刷。文章评论和友链仍需审核。

## 文章缓存

文章来源为 `mikoto2464/mikoto2464.github.io` 的 `master` 分支 `_posts`。博客服务运行时每天北京时间 03:00（前一日 UTC 19:00）自动检查；管理页可查看下次计划、最近自动执行结果，或点击「立即同步」。服务不在运行时会跳过当次计划。管理员也可以在服务器本地运行 `blog --database blog-data/blog.sqlite sync` 手动同步，使用 `status` 查看文章快照状态。

文章快照保存到 SQLite，浏览列表、正文和全文搜索不会请求 GitHub；重启后继续使用已保存的内容。自动和手动同步都用目录 ETag 和文章 SHA：没有变化只检查目录，只有变动的文章才下载正文。任意新正文下载失败时保留整个旧快照，下次同步可重试。

搜索支持标题、正文和标签，忽略英文大小写，展示命中的正文片段并高亮关键词。首次搜索加载当前版本的索引，后续输入在浏览器本地处理；文章和索引按快照版本缓存，手动更新后自动失效。

文章原地址按原博客的 `/posts/YYYY/MM/DD/title.html` 生成，标题保留大小写，将空格及标点折叠为连字符，中文使用 URL 编码。例如 `2026-11-04-BUUCTF 特殊的BASE64.md` 对应 `https://0721.es/posts/2026/11/04/BUUCTF-%E7%89%B9%E6%AE%8A%E7%9A%84BASE64.html`。旧快照中的派生链接在读取时纠正并更新版本标识，无须重新下载正文，公开读取仍不写入数据库。Markdown 渲染后的相对图片、链接和 HTML 图片地址按该原地址解析，例如 `1.png` 对应 `https://0721.es/posts/2026/11/04/1.png`，不会误请求博客根目录；代码块里的示例不改写。旧 `mikoto2464.github.io` 资源地址直接使用其正式域名 `0721.es`，减少跳转。

网站图标复用原博客 `static/img/favicon.ico`，Apple 图标复用 `static/img/logo.png`，打包到本站本地资源中。

## 主题与正文排版

默认配色为 Material Tonal Spot（种子色 `#c85045`），深色与原 Hyprland/Quickshell Matugen 暗色主题完全一致（背景 `#1a1110`、主色 `#ffb4aa`），并提供同源浅色版本。访客可在导航栏「外观」切换深色 / 浅色 / 跟随系统，站点设置了壁纸时还可关闭壁纸；偏好只保存在浏览器本地。切换主题时支持 View Transitions 的浏览器从点击位置圆形展开新配色。

### 壁纸与主题色

管理页「外观与主题色」的取色流程（`web/src/theme/extract.ts`）参考 Quickshell 的 `generate_colors_material.py` 与 `scheme_for_image.py`：

1. 浏览器把图片压缩为长边 ≤ 2560 px 的 WebP（不支持时 JPEG，压缩后 ≤ 8 MiB）；
2. 缩放到面积 ≤ 128²，`QuantizerCelebi(128)` 量化，`Score.score()` 给出最多 6 个候选种子色，第一个为推荐；
3. 长边 ≤ 128 px 的缩略图计算 Hasler–Süsstrunk 色彩丰富度，< 40 推荐 Neutral，否则 Tonal Spot；
4. 同一种子色、对比度 0 同时生成深色与浅色两套 Material 角色，映射为 CSS 变量（`bg`、`surface*`、`text*`、`border`、`accent*`、`secondary*`、`info*`=tertiary、`danger*`；`success/warning` 为固定色经 `Blend.harmonize` 向种子色偏转）。

管理员可以改选其他候选色或用取色器自定义种子色，也可在 Tonal Spot / Vibrant / Expressive / Fidelity / Content / Neutral / Monochrome 之间切换；不上传壁纸时同样可以只设置主题色。壁纸效果包括背景模糊（0–40 px）、遮罩强度（0–95%）与卡片不透明度（30–100%）。编辑时整站实时预览，保存前不影响其他访客。

服务端把壁纸和配色存于同一行 `site_theme`（迁移 `0005`），保证图片与配色一起变化；不另建文件目录，随数据库一起备份。接口：

- `GET /api/blog/theme`：公开读取版本、壁纸地址、两套配色、种子色、方案与效果；无记录时 `palettes` 为 `null`，使用内置配色。
- `GET /api/blog/theme/wallpaper?v=版本`：壁纸图片，地址带版本，按 `immutable` 长期缓存。
- `POST /api/blog/manage/theme`（管理员，≤ 12 MiB）：`image` 为压缩后图片的 Base64；不传 `image` 时 `keep_wallpaper` 决定保留还是移除现有壁纸。只接受 WebP/JPEG/PNG/AVIF（按文件头识别），配色键须为小写短横线名、值须为 `#rrggbb`。
- `POST /api/blog/manage/theme/reset`（管理员）：移除壁纸并恢复默认外观。

`src/theme/index.ts` 把当前模式的配色写到 `:root` 并缓存到 localStorage（`blog-theme-v1`、访客偏好 `blog-appearance-v1`），`index.html` 内联脚本在样式加载前先套用缓存，避免闪烁。有壁纸时 `html.has-wallpaper` 让卡片、面板变为毛玻璃（`--pane*`、`--glass-blur`）；无壁纸时背景是缓慢漂移的主题色光斑。新样式不要写死颜色，使用变量或 `color-mix`。取色库只在管理页按需加载，不进入读者的首屏脚本。

### 动效

动效统一使用 M3 emphasized 曲线（`styles/material.css`）：路由淡入上浮、文章卡片与留言逐条错峰入场、按钮水波纹（`data-no-ripple` 可关闭）、顶部加载进度条（180 ms 内完成的请求不显示）、阅读进度条（CSS scroll-driven animation）、回到顶部按钮、对话框缩放进出、导航栏滚动后转为半透明模糊。系统开启「减少动态效果」时以上动画全部停用。

### 正文排版

标明且支持的语言使用本地语法高亮，其余保留原文。代码块工具栏显示语言，可复制原始文本或切换自动换行。默认保留缩进、横向滚动和多行代码的行号；自动换行时隐藏行号，避免行号错位。数学公式支持 `$…$`、`$$…$$`、`\(…\)` 和 `\[…\]`，由本地 KaTeX 与本地字体渲染；行内代码和围栏代码中的公式符号不参与解析。正文 HTML 先清理，再插入受限的公式渲染结果和代码工具栏，移除文章自带的浮动、定位样式及事件属性。

图片居中独占行、保持原始比例并适应阅读列宽；代码、宽表格和长公式在各自容器内横向滚动，不撑宽页面。浏览器回归命令：`uv run --with playwright python scripts/test-blog-presentation.py`。默认检查本地 `8082` 端口。测试文章只在浏览器中拦截，不写入服务器。

## 时间线与加载

首页右侧「筛选」集中提供全文搜索、日期和标签，窄屏时出现在列表上方。标签按全站文章元数据统计，按文章数量降序列出。三种条件可同时使用；已选条件可分别移除，「清除全部」会重置三种条件。筛选地址可收藏或分享；点击正文里的标签会直接打开该标签的全站结果。

首页按发布日期从新到旧排列，细分到日，使用「2026 年 11 月 4 日」格式标注时间线；同一天的文章按源文件标识稳定排序，不以修改时间冒充发布时间。跨页加载同一天的文章合并到同一个日期分段。每批默认 10 篇，管理员可用 `blog --database blog-data/blog.sqlite page-size 20` 设置为 1–100，统一应用于时间线和搜索结果。接近列表底部自动加载下一批，也可点击按钮加载。打开正文再返回会保留已加载的文章、筛选条件和滚动位置。

日期筛选默认只展示年份。点年份或月份可筛选，点旁边的箭头可展开下一级而不改变筛选；打开带日期的链接会自动展开对应路径。选择年份、月份、日期或输入搜索后，结果淡入并平滑滚动定位；切换时暂时保持列表高度，避免结果变少导致浏览器突然跳位，连续操作只定位最新结果，用户主动滚动可中止动画。系统开启减少动态效果时直接定位。地址中的 `?archive=YYYY`、`?archive=YYYY-MM` 或 `?archive=YYYY-MM-DD` 可收藏、分享，日期验证遵循真实日历（包括闰年）。搜索仍覆盖所有已同步正文，不局限于已加载的页面；搜索结果与时间筛选组合使用，继续按后台配置的批次显示。

公开接口 `GET /api/blog/timeline?period=2026-11-04&cursor=…` 返回当前批次元信息、后台配置的 `page_size`、完整年月统计（每个月包含按天统计的 `days` 数组）、筛选后的总数、快照版本及下一页游标。省略 `limit` 时采用后台配置，兼容原有显式 `limit=1–100` 调用。正文只在打开文章或首次全文搜索时读取。游标绑定版本与时间筛选；版本更新时前端重新加载当前时间线，失败时保留已有结果并允许重试。旧 `/api/blog/posts` 数组接口保持兼容。浏览器回归：`uv run --with playwright python scripts/test-blog-timeline.py [--base https://h1kari.cn]`，包含只读实站检查和 40 篇拦截测试文章。

## 浏览历史

文章使用 `/?post=文章标识`，打开文章与切换时间筛选会添加真实浏览历史；鼠标侧键、浏览器后退和前进与页面返回按钮一致。同一页面内返回列表保留已加载文章、搜索、筛选和滚动位置，前进回正文恢复阅读位置。直接打开文章时，页面返回按钮安全返回站内列表。旧 `/#文章标识` 链接仍可打开，并自动替换成新地址。搜索关键词使用 `q` 参数，输入时只替换当前记录，不会按字制造历史记录。

