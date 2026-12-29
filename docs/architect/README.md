# 架构说明

本文档描述 `hust-cli` 的当前架构边界。协议细节见 [`protocol.md`](./protocol.md)。

## 分层

```text
cli/            参数解析，只声明命令、选项与稳定命令 ID
  └── app/      命令编排：读会话、创建客户端、调用 provider、组装输出
        ├── auth/        CAS 与子系统会话、凭据存储
        ├── providers/   校园业务接口与响应解析
        ├── state/       运行时 HTTP 客户端与 Cookie 容器
        ├── config/      应用配置、路径、构建信息与运行形态
        ├── output/      Card / Table / Hint 与 JSON 信封
        └── common/      金额、学期、时间、系统信息等强类型
```

约束：

1. `cli/` 不访问网络、不读写文件；只负责参数与 `Command::id()` / `Command::source()`。
2. `app/` 负责编排，不实现协议解析；所有用户可见展示通过 `output::Type` 返回。
3. `auth/` 管理 CAS 会话、子系统换票与凭据读写；凭据统一存放在 `config/credentials.json`。
4. `providers/` 只返回强类型数据或返回 `AppError`，不打印输出。
5. `state/http.rs` 手动驱动重定向，逐跳收集 `Set-Cookie`，避免 reqwest 自动重定向丢失中间 Cookie。
6. `state/cookies.rs` 按 domain/path/secure/过期时间匹配 Cookie；不使用系统密钥链。
7. 写文件统一通过 `config::app_paths::write_atomic` 原子替换。

## 输出与错误

- 人类可读输出由 `output::{Card, Table, Hint}` 与 `Theme` 组成，默认彩色；非 TTY、`--no-color`、`NO_COLOR`、`TERM=dumb` 回退到 `Theme::NoColor`。
- `--json` 输出统一信封：成功走 stdout，失败走 stderr；`--json` 下关闭 `-vvv` 的终端日志镜像，日志仍写文件。
- `AppError` 按 `ErrorKind` 映射退出码：参数 2，认证/交互 3，网络 4，上游格式 5，配置 6，其它 1。

## 认证与数据流

```text
扫码登录 / 手动导入
  └── CAS TGC + one accessToken + 用户信息
        └── credentials.json（session:cas）
              ├── mhub: /cas/login?service=... -> JSESSIONID
              ├── hubs: /cas/login -> JSESSIONID + XSRF-TOKEN
              ├── one:  OAuth2 code -> accessToken（失效自动刷新）
              └── sdhq: /cas/login?service=... -> ASP.NET_SessionId
```

子系统登录都严格按 `TGC → 子系统 /cas/login → 子系统 Cookie` 驱动，不跨域复制 CAS Cookie。

## 目录约定

| 路径 | 用途 |
|---|---|
| `app/cli/src/cli/` | clap 命令定义 |
| `app/cli/src/app/` | 命令处理器 |
| `app/cli/src/auth/` | CAS、子系统会话、会话文件存储 |
| `app/cli/src/providers/` | mhub / hubs / one / sdhq 协议实现 |
| `app/cli/src/state/` | HTTP 客户端、Cookie 容器、响应落盘 |
| `app/cli/src/common/` | 金额、学期、时间、UUID、系统信息 |
| `app/cli/src/output/` | 终端渲染与 JSON 输出 |
| `app/cli/tests/` | 协议与 CLI 集成测试 |
| `resources/tests/` | 脱敏测试夹具与说明 |
| `docs/architect/` | 架构与协议文档 |

## 新增能力清单

1. 先取得脱敏抓包，补充到 `resources/tests/<子系统>/`，并更新 `protocol.md`。
2. 在 `app/cli/src/providers/<子系统>/` 增加解析与请求函数，返回强类型结构体；不要假设响应一定是 JSON。
3. 在 `app/cli/src/app/` 增加命令编排，使用 `output::{Card, Table, Hint}` 返回展示结果。
4. 在 `app/cli/tests/` 增加 wiremock 协议测试与 CLI 黑盒测试；测试不访问真实域名。
5. 写操作必须单独评审，并支持 `--dry-run`、`--yes` 与审计日志（当前版本未包含写操作）。
