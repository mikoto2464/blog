# blog

个人博客（Rust axum + Vue 3）。

```bash
(cd web && npm ci && npm run build)
cargo build --release
target/release/blog --database blog-data/blog.sqlite serve --listen 127.0.0.1:8082 --web web/dist
```

子命令：`serve`、`sync`、`status`、`set-admin`、`page-size`、`pending`、`moderate`。详见 [docs/BLOG.md](docs/BLOG.md)。
