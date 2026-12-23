# TodoNotify

定时提醒服务：按规则到点发通知；需要确认的提醒，没确认就隔一段时间再发，直到确认为止。

单个二进制加一个 SQLite 数据库，管理面板内嵌，用 Docker 一条命令就能跑起来。

## 功能

- **提醒规则**：周期循环（如「7 天一周期的第 1、2 天」）、日程（指定日期）、每月、每年、每周、每天，一天可以设多个时间；还能再按工作日、休息日、法定节假日筛选。
- **节假日**：数据来自 [holiday-cn](https://github.com/NateScarlet/holiday-cn)，含调休，每天自动同步，所有用户共用。
- **确认与重发**：需要确认的提醒按设定的间隔重发，可以限制次数；通知里可以附确认链接，点开就能确认。
- **即时通知**：临时要发条消息，选好渠道、填上标题和正文就能马上发出去。
- **10 种通知渠道**：每种都按官方文档接入，能用上各自的特色功能，见[通知渠道](#通知渠道)。
- **多用户**：用管理员密钥登录后可以给别人建密钥，每个密钥各管各的渠道、任务和记录。
- **接入 AI 助手**：自带 MCP 服务，对 AI 说一句「每月 5 号上午 9 点提醒我交房租」，选好渠道就能建好任务，见[接入 AI 助手](#接入-ai-助手)。

## 部署

### Docker Compose

下载仓库里的 [docker-compose.yml](docker-compose.yml)，把 `ADMIN_KEY` 改成你自己的密钥，然后：

```bash
docker compose up -d
```

### docker run

```bash
docker run -d --name todo-notify \
  -p 8080:8080 -v "$PWD/data:/data" \
  -e ADMIN_KEY=换成你的密钥 -e TZ=Asia/Shanghai \
  --stop-timeout 30 --restart unless-stopped \
  ghcr.io/h88782481/todonotify:latest
```

启动后打开 `http://服务器地址:8080`，用 `ADMIN_KEY` 登录。

- 镜像目前只有 linux/amd64。
- `latest` 跟着最新正式版走；想固定版本就用 `:1.0.0` 或 `:1.0` 这样的标签。
- 数据都在挂载的 `data` 目录里（SQLite 数据库 `data.db`），停掉容器后复制整个目录就是完整备份。
- 国内拉 `ghcr.io` 慢的话，可以给 Docker 配代理或镜像加速。

### 环境变量

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `ADMIN_KEY` | 必填 | 管理员密钥：英文字母、数字和英文符号，不能有空格，至少 8 位。带符号时在 compose 里用引号括起来，如 `"123abc.1233"`；`$` 要写成 `$$` |
| `TZ` | `Asia/Shanghai` | 提醒规则按这个时区计算 |
| `PUBLIC_URL` | 无 | 对外访问地址，和反代的地址一致，如 `https://todo.example.com`；通知里的确认链接以它开头，不设就不附链接 |
| `BIND_ADDR` | `0.0.0.0:8080` | 监听地址 |
| `DATA_DIR` | `data`（镜像里是 `/data`） | 数据目录，数据库是其中的 `data.db` |
| `HOLIDAY_URL` | holiday-cn 的 jsDelivr 地址 | 节假日数据地址，`{year}` 会换成年份；同步时直连，连不上就换成镜像地址 |
| `RUST_LOG` | `info,rmcp=warn` | 日志级别；`rmcp` 是 MCP 用的库，每个请求都会记几行，默认只看警告 |

代理不走环境变量，程序也不读 `HTTPS_PROXY` 这类变量，而是在面板里给每个渠道单独设置，见[通知渠道](#通知渠道)。

### 反向代理

反代好之后把 `PUBLIC_URL` 设成反代的地址，通知里的确认链接才打得开。面板和确认页都用相对路径，挂在子路径下也可以，这时 `PUBLIC_URL` 要带上子路径，如 `https://example.com/todo`：

```nginx
location /todo/ {
    proxy_pass http://127.0.0.1:8080/;
}
```

## 使用

1. 在「渠道」页添加通知渠道，保存前可以先「发送测试」看看效果。
2. 在「任务」页新建任务：选提醒方式、日子筛选、时间和渠道，表单下方会预览接下来几次提醒的时间。要确认的提醒勾上「需要确认」，再设好重发间隔和次数；设了 `PUBLIC_URL` 的话，通知里会附上确认链接。任务列表里点「测试」，会立即往它的渠道发一条标题带「测试」的通知，不记入提醒记录，也不影响之后的提醒。
3. 在「即时通知」页勾选渠道、填标题和正文，点「发送」马上发出去，不记入提醒记录。
4. 在「记录」页查看每次提醒发了几次、有没有确认，也可以直接在这里确认。
5. 「节假日」页可以查看已同步的节假日数据。
6. 在「MCP」页生成令牌，让 AI 客户端来管理提醒，见[接入 AI 助手](#接入-ai-助手)。
7. 管理员在「密钥」页给别人建密钥。

## 通知渠道

| 渠道 | 可以设置 | 确认链接 |
| --- | --- | --- |
| 企业微信（群机器人） | 文本或模板卡片、@ 手机号、@所有人 | 卡片按钮 |
| 钉钉（群机器人） | 加签、文本或 ActionCard 卡片、@ 手机号、@所有人 | 卡片按钮 |
| 飞书（群机器人） | 签名校验、文本或消息卡片、卡片标题颜色、@所有人 | 卡片按钮 |
| Server酱（Turbo、³） | 消息通道、标签 | 正文链接 |
| PushPlus | 发送渠道（公众号、App、企业微信、邮件、短信等）、渠道编码、群组编码 | 正文链接 |
| Bark | 提醒级别（含重要警告）、音量、铃声、持续响铃、分组、图标 | 点通知打开；重发时替换旧通知 |
| Telegram | API 地址（可填反代）、话题、静默发送 | 消息按钮 |
| ntfy | 优先级、标签（可显示为 emoji）、图标、访问令牌 | 点通知打开，或点按钮直接确认；重发时替换旧通知 |
| Gotify | 优先级 | 点通知打开 |
| Webhook | 请求头、请求体模板 | 模板里的 `{link}` |

每个渠道都可以单独设置代理，支持 `http://`、`https://`、`socks5://` 和 `socks5h://`（由代理解析域名），留空直连。比如只给 Telegram 配代理，企业微信、钉钉这些国内服务照常直连。

## 接入 AI 助手

MCP 服务的地址是 `/mcp`（Streamable HTTP），和面板同一个端口。在「MCP」页点「生成令牌」，把给出的配置复制到 AI 客户端的 MCP 配置里，如 `~/.cursor/mcp.json`：

```json
{
  "mcpServers": {
    "todo-notify": {
      "url": "http://服务器地址:8080/mcp",
      "headers": { "Authorization": "Bearer 令牌" }
    }
  }
}
```

- **能做什么**：查看、新建、修改、停用、删除任务，查看和确认提醒，都只限令牌主人自己的。新建任务前，AI 会先问你用哪些渠道发。渠道只看得到名称和类型，看不到机器人地址、Token；不能改渠道和密钥，也不能直接发通知。
- **令牌**：每人一个，只在生成时显示一次，只能用来连 `/mcp`。长期有效，重新生成、删了密钥或改了 `ADMIN_KEY` 才作废。
- **网络**：从本机连的客户端（如 Claude Code）填内网地址就行。Claude 网页版和桌面版是从云端连过来的，服务要有公网 HTTPS 地址，端口必须是 443。

## 发布新版本

推送 `v主版本.次版本.修订号` 格式的标签，GitHub Actions 就会构建镜像推到 GHCR：

```bash
git tag v1.0.0
git push origin v1.0.0
```

`v1.0.0` 会推出 `1.0.0`、`1.0` 和 `latest` 三个镜像标签；预发布版本（如 `v1.1.0-rc.1`）只推它自己的版本号，不动 `latest`。构建进度在仓库的 Actions 页查看。

GHCR 上新建的包默认是私有的。第一次发布后，到 GitHub 个人主页的 Packages 里打开 `todonotify`，在 Package settings 里把可见性改成 Public，之后拉取就不用登录了。

## 自己构建

```bash
cargo build --release          # 产物在 target/release/todo-notify
docker build -t todo-notify .
```

国内构建镜像可以把基础镜像和 crates.io 都换成国内镜像源：

```bash
docker build -t todo-notify \
  --build-arg RUST_IMAGE=docker.m.daocloud.io/library/rust:1-slim-trixie \
  --build-arg RUNTIME_IMAGE=docker.m.daocloud.io/library/debian:trixie-slim \
  --build-arg CRATES_MIRROR=sparse+https://rsproxy.cn/index/ \
  .
```

## 接口

网页面板和小程序用的是同一套接口，都在 `/api` 下：

- **登录**：`POST /api/login`，请求体 `{"key": "密钥"}`，返回 `{"token": "…"}`。密钥不对时等一秒才回，防止爆破。
- **鉴权**：之后的每个请求都在请求头里带 `Authorization: Bearer <令牌>`。网页把令牌存在浏览器本地，小程序用 `wx.setStorageSync` 存。
- **令牌作废**：30 天没用就作废，`POST /api/logout` 立即作废；删了密钥或改了 `ADMIN_KEY`，对应的令牌也作废。
- **时间格式**：接口返回的时间都是服务器时区的 RFC 3339，如 `2026-11-28T09:30:00+08:00`，截前 16 位就是要显示的时间，客户端不用换算时区。
- **服务端信息**：`GET /api/meta` 返回时区 `tz`、服务器当前时间 `now`、对外地址 `public_url` 和各渠道的表单 `channels`。客户端照着渲染渠道表单，用 `now` 末尾的时差算服务器时区的「今天」。
- **其余接口**：见 `src/modules/mod.rs` 里的路由，请求体和返回值与网页面板一致。

## 开发

```
src/
├── core/                 配置、数据库、错误类型、共享状态
├── modules/
│   ├── auth/             登录、令牌与鉴权
│   ├── user/             密钥管理
│   ├── channel/          通知渠道
│   │   └── provider/     各渠道的实现，一个渠道一个文件
│   ├── task/             任务与提醒规则
│   ├── reminder/         提醒记录、发送引擎、确认页
│   ├── calendar/         节假日数据与同步
│   ├── mcp/              MCP 服务：令牌与给 AI 用的工具
│   ├── meta.rs           客户端登录后取的服务端信息
│   └── view.rs           网页面板
└── web/                  面板页面，编译时嵌进二进制
```

加一个通知渠道：

1. 在 `src/modules/channel/provider/` 新建一个文件，写好配置结构并实现 `Provider`：`FORM` 是客户端上的表单，`send` 负责发送。
2. 在 `provider/mod.rs` 里加一行 `mod`，再在 `channels!` 里登记一行。

网页和小程序会自动出现新渠道的表单，客户端不用改。删渠道反过来做即可。
