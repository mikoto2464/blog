//! `blog` — blog server and maintenance commands.
use blog::{articles, settings, site};
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "blog", about = "博客：文章同步、评论、友链与留言板", version)]
struct Cli {
    /// SQLite database file (created on first start).
    #[arg(long, global = true, default_value = "data/blog.sqlite")]
    database: std::path::PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 启动博客站点
    Serve {
        #[arg(long, default_value = "127.0.0.1:8082")]
        listen: std::net::SocketAddr,
        /// 前端构建目录（web/dist）
        #[arg(long, default_value = "web/dist")]
        web: std::path::PathBuf,
        /// 仅供本机 HTTP 调试
        #[arg(long)]
        allow_http_cookies: bool,
    },
    /// 立即从 GitHub 同步文章
    Sync,
    Status,
    /// 创建或重设博客管理员；从标准输入读取一行密码
    SetAdmin {
        username: String,
    },
    PageSize {
        size: u8,
    },
    Pending {
        content: site::Content,
    },
    Moderate {
        content: site::Content,
        id: i64,
        decision: Decision,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Decision {
    Approve,
    Reject,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .init();
    let pool = site::connect(&cli.database).await?;
    match cli.command {
        Command::Serve {
            listen,
            web,
            allow_http_cookies,
        } => {
            anyhow::ensure!(
                !allow_http_cookies || listen.ip().is_loopback(),
                "明文 cookie 仅允许本机监听"
            );
            anyhow::ensure!(
                web.join("index.html").is_file(),
                "前端未构建，请先在 web/ 运行 npm run build"
            );
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, "blog listening");
            tokio::spawn(site::run_article_schedule(pool.clone()));
            axum::serve(
                listener,
                site::router(pool.clone(), web, !allow_http_cookies),
            )
            .with_graceful_shutdown(shutdown_signal())
            .await?;
            pool.close().await;
        }
        Command::Sync => {
            let status = articles::sync(&pool)
                .await
                .map_err(|e| anyhow::anyhow!("文章同步失败: {e:?}"))?;
            println!("{}", serde_json::to_string(&status)?);
        }
        Command::Status => println!(
            "{}",
            serde_json::to_string(&articles::status(&pool).await?)?
        ),
        Command::SetAdmin { username } => {
            anyhow::ensure!(
                !std::io::IsTerminal::is_terminal(&std::io::stdin()),
                "请通过管道提供密码，避免终端回显"
            );
            let mut password = String::new();
            std::io::stdin().read_line(&mut password)?;
            if password.ends_with('\n') {
                password.pop();
                if password.ends_with('\r') {
                    password.pop();
                }
            }
            site::set_admin(&pool, &username, password).await?;
        }
        Command::PageSize { size } => {
            anyhow::ensure!((1..=100).contains(&size), "每批文章数量应为 1–100");
            settings::set_setting(&pool, "blog_page_size", &size.to_string()).await?;
        }
        Command::Pending { content } => println!("{}", site::submissions(&pool, content).await?),
        Command::Moderate {
            content,
            id,
            decision,
        } => {
            site::moderate(&pool, content, id, matches!(decision, Decision::Approve)).await?;
        }
    }
    Ok(())
}

async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    tracing::info!("shutting down");
}
