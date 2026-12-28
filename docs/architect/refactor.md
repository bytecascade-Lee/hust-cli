# Rust 侧重构建议：降低代码熵

> 范围：`src/**`（约 1.69 万行，104 个文件）与 `tests/**`（约 0.42 万行，23 个文件）；不包含 `scripts/**` 与 Python 侧。
> 对照文档：[`README.md`](./README.md)（分层约束）、[`protocol.md`](./protocol.md)、[`interactive.md`](./interactive.md)。

## 0. 结论

现有分层（`cli → app → auth / providers / state / output / common`）是成立的，主要问题不是分层错误，而是**重复的胶水代码**和**同一规则的多个事实来源**。最值得做的四件事：

1. **app 层会话生命周期**：13 个业务 handler 复制同一段“加载会话 → 建 HTTP 客户端 → 执行 → Cookie 变化则回写”。收敛为 `app::Session`，每个命令净减约 10 行。
2. **auth 子系统会话**：9 个子系统模块各写一遍 `has_session_cookie` / `login_at` / 清理旧 Cookie / 解析 host，`domain_matches` 有 3 份实现和 3 处内联复制；`site.rs` 里还有两段 9 分支的 `match`。把 Cookie 操作下沉到 `state::cookies`，把可复用的 CAS 子系统登录流程收敛到 `auth/subsystem.rs`，特殊站点保留显式实现。
3. **providers 公共解析**：`selector()` / `normalized_text()` 在 5 个文件里重复，`one.rs` 的两个 POST 调用重复同一套认证失效判定，`phone.rs` / `lost.rs` 重复同一组 JSON 请求头。提取一个小型 `providers/html.rs` 和少量局部 helper。
4. **清掉明确的死代码与小不一致**：9 个未被调用的 `auth::*::login()` 包装、未读取的 `HttpResponse::final_url`、`Theme` 与 `console::caps` 两套颜色判定、`write_png` 绕过 `write_atomic`、`SiteSpec` 的 `header_builder` 会静默覆盖 `default_headers`。

不做“通用 provider trait / 插件注册表 / 依赖注入框架”。现有 10 个站点用显式 match 和每站点一个 `site_with` 已经足够清楚；测试里有 47 处调用 `site_with`，保持这些签名稳定即可。

---

## 1. 当前快照

| 模块（含所属父模块 `.rs`） | 文件数 | 行数（含内联测试） | 职责 |
|---|---:|---:|---|
| `src/cli.rs` + `src/cli/` | 17 | 765 | clap 参数与稳定命令 ID / source |
| `src/app.rs` + `src/app/` | 20 | 3696 | 命令编排、展示数据组装 |
| `src/auth.rs` + `src/auth/` | 15 | 1642 | CAS、OAuth2、子系统换票、会话与凭据文件 |
| `src/providers.rs` + `src/providers/` | 20 | 6018 | 站点客户端、业务端点、HTML / JSON / XML 解析 |
| `src/state.rs` + `src/state/` | 3 | 782 | 手动重定向 HTTP 客户端、CookieJar |
| `src/output.rs` + `src/output/` | 6 | 1063 | Card / Table / Hint / Theme / JSON 信封 |
| `src/config.rs` + `src/config/` | 5 | 709 | 路径、应用配置、构建信息 |
| `src/logger.rs` + `src/logger/` | 5 | 1073 | 文件日志、格式、级别、回收 |
| `src/common.rs` + `src/common/` + `src/util.rs` + `src/util/` | 7 | 759 | 时间、金额、学期、平台、二维码 |

调用方向与 [`README.md`](./README.md) 一致：

```text
main.rs
  └── cli.rs（clap 定义；不访问网络/文件）
        └── app.rs → app/（编排）
              ├── auth/（会话、子系统登录、存储）
              ├── providers/（站点客户端 SiteClient + 解析）
              │     └── auth::<site>（登录流程） / state::{http,cookies}
              ├── config/ + state/http.rs（客户端与落盘）
              ├── output/（静态结果渲染）
              └── common/ + util/（通用类型与工具）
```

已经做得好的部分（不要动）：

- `state/http.rs` 手写重定向并逐跳收集 `Set-Cookie`，`--dump-dir` 脱敏落盘。
- `output` 的 `Card / Table / Hint` 纯静态渲染与统一 JSON 信封。
- `interactive.md` 约定的 `Prompt` 抽象，交互测试通过 `ScriptedPrompt` 覆盖。
- 每个命令的 `cli` 参数 + `id()/source()` 显式映射；虽然重复，但稳定且易读。
- provider 内联单测（解析纯函数）与 `tests/` 的 wiremock 集成测试分层合理。

---

## 2. 重构清单

| 优先级 | 项 | 位置 | 问题类型 | 预估收益 | 风险 |
|---|---|---|---|---|---|
| P0 | app 会话生命周期收敛为 `Session` | `src/app/*.rs` | 重复 13 份；错误文案分散 | 净减约 100~120 行，命令入口更短 | 低（纯机械迁移） |
| P0 | 删除 9 个未使用的 `auth::*::login()` | `src/auth/*.rs` | 死代码（public 所以无警告） | 约 45 行 | 极低 |
| P1 | Cookie 域名/清理操作下沉 | `state/cookies.rs`、`auth/{ecard,petyxy,<site>}.rs` | 重复 3 份 + 3 处内联 | 约 50~70 行 | 低 |
| P1 | 通用 CAS 子系统登录 helper | `auth/*.rs`、`providers/site.rs` | 9 个模块重复同一流程 | 约 150~250 行 | 中（需逐站点核对差异） |
| P1 | `providers/html.rs` 解析 helper | `providers/*.rs`（6 处） | 重复 5+ 份 | 约 60~80 行 | 低 |
| P1 | `one.rs` 请求逻辑去重 | `providers/one.rs` | 两个函数重复 50 行认证判定 | 约 40~50 行 | 低 |
| P2 | `hkwxy` JSON POST 公共化 | `providers/{phone,lost,hkwxy}.rs` | 4 个请求头常量/构造重复 | 约 20 行 | 低 |
| P2 | 灵活数值反序列化共享 | `providers/{mhub/free_room,hubs/schedule}.rs` | `Numberish` + 两个 u32 反序列化器重复 | 约 30 行 | 低 |
| P2 | 时间格式化 / 占位符小工具 | `common/time.rs`、`app/*.rs` | `format_time` 3 份；`nonzero/optional` 十余处 | 约 30 行 | 低 |
| P2 | 配置文件 JSON 读写小工具 | `config.rs`、`auth/store/file.rs` | 读空文件 / 缺文件 / JSON 报错逻辑重复 | 约 25 行 | 低 |
| P2 | 颜色判定单一来源 | `console.rs`、`output/theme.rs` | `NO_COLOR` / `TERM=dumb` 两套实现 | 统一行为 | 低 |
| P2 | 小一致性修复 | `site.rs`、`app/auth.rs`、`auth/one.rs` | 隐式覆盖、绕过原子写、Cookie 未按域查找 | 消除隐患 | 低 |
| P2 | 测试公共 helper | `tests/*.rs` | `hust()` 7 份，登录 mock 3+3+2 份，Cookie 插入 10 份 | 约 100+ 行 | 低 |

---

## 3. 详细方案

### 3.1 P0：app 层会话生命周期收敛为 `Session`

**现状**

以下代码块在 `src/app/` 的 13 个业务 handler 中原样重复（`balance`、`bill`、`course`、`exam`、`free_room`、`grade`、`homework`、`library`、`lost`、`phone`、`register`、`schedule`、`sport`），`auth::status` 也有一份近似的加载逻辑：

```rust
// src/app/bill.rs:15-35
let credential_store = open_store();

let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
    return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
};
let original_cookies = saved.cookies.clone();
let mut jar = saved.cookies;
let client = HttpClient::with_dump_dir(dump_dir)?;

let page = {
    let mut site = ecard::site(&client, &mut jar);
    ecard::fetch_page(&mut site, args.page, args.size).await?
};

if jar != original_cookies {
    session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
}
```

`original_cookies` 在 `src/app` 中出现 26 次；每个 handler 都自己决定“未登录”的文案、HttpClient 构造和 Cookie 回写时机。`seat.rs` 因为接口无需认证，是唯一不遵守此模板的命令——这是合理的例外。

**目标形态**

新增 `src/app/session.rs`（或直接放进 `src/app.rs`）：

```rust
// src/app/session.rs
use std::path::Path;

use crate::app::open_store;
use crate::auth::store::file::FileStore;
use crate::auth::{session, store};
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

/// 一次需要 CAS 会话的命令执行上下文
pub(crate) struct Session {
    store: FileStore,
    saved_cookies: CookieJar,
    pub(crate) cookies: CookieJar,
    pub(crate) http: HttpClient,
}

impl Session {
    pub(crate) fn open(dump_dir: Option<&Path>) -> Result<Self, AppError> {
        let store = open_store();
        let saved = session::load(&store)
            .map_err(store::to_app_error)?
            .ok_or_else(|| {
                AppError::auth_required("未登录").with_hint("运行 hust auth login")
            })?;
        let http = HttpClient::with_dump_dir(dump_dir)?;
        Ok(Self {
            store,
            saved_cookies: saved.cookies.clone(),
            cookies: saved.cookies,
            http,
        })
    }

    /// 会话 Cookie 有变化时回写；保持“只持久化服务端新下发的 Cookie”语义
    pub(crate) fn finish(self) -> Result<(), AppError> {
        if self.cookies != self.saved_cookies {
            session::update_cookies(&self.store, &self.cookies)
                .map_err(store::to_app_error)?;
        }
        Ok(())
    }
}
```

命令入口变成：

```rust
pub async fn run(args: BillArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let mut session = Session::open(dump_dir)?;
    let page = {
        let mut site = ecard::site(&session.http, &mut session.cookies);
        ecard::fetch_page(&mut site, args.page, args.size).await?
    };
    session.finish()?;
    Ok(bill_table(&page, args.full))
}
```

要点：

- **借用**：`&session.http` 与 `&mut session.cookies` 是对结构体不同字段的借用，Rust 允许同函数内拆分借用；`site` 的借用结束后再调用 `session.finish()`。
- **行为保持**：当前错误路径（`?` 提前返回）不会回写 Cookie；改成 `Session::finish()` 放在末尾也保持这一点。若将来希望“刷新了 token 但业务请求失败也保存”，那是单独的行为变更，不要在这次纯重构里做。
- **`auth::status`**：它需要 `user_info` / `expired_at`，且不写回 Cookie，建议在 `session.rs` 增加一个 `require` helper 复用“未登录”错误即可，不必强行套进 `Session`：

```rust
pub fn require(store: &dyn CredentialStore) -> Result<CasSession, AppError> {
    load(store)
        .map_err(crate::auth::store::to_app_error)?
        .ok_or_else(|| AppError::auth_required("未登录").with_hint("运行 hust auth login"))
}
```

- **`balance.rs`**：`run<P: Prompt>` 签名不变；`electricity::run` 里 `LiveSource` 目前持有 `client`/`jar`，可以继续接收 `&session.http` / `&mut session.cookies`，不必改动 `RoomSource` trait。
- **`seat.rs`**：保持独立，不经过 `Session`。

**验收**：所有现有集成测试与 CLI 黑盒测试不改断言即通过；`grep -rn "original_cookies" src/app` 无结果；`app/*.rs` 中只剩 `Session::open` 一处“未登录”文案。

---

### 3.2 P1：auth 子系统登录与 Cookie 操作

#### 3.2.1 删除未使用的 `login()` 包装

9 个子系统模块都导出：

```rust
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, MHUB_BASE_URL).await
}
```

实际调用点只有 `providers/site.rs` 的 `login()` match，而那里调用的是带地址参数的 `login_at`（测试需要自定义 mock 地址）；`login()` 在 `src/` 和 `tests/` 均无调用。因为它们是 `pub`，编译器不会报 dead_code。**直接删除这 9 个 `login()`**（`auth/{ecard,hkwxy,hubs,library,mhub,petyxy,register,sdhq,smartcourse}.rs`），保留 `login_at` 与常量。

#### 3.2.2 Cookie 域名匹配与按名清理下沉到 `state::cookies`

证据：

- `domain_matches` 定义在 3 处：`src/state/cookies.rs:174-181`（私有）、`src/auth/ecard.rs:126-133`、`src/auth/petyxy.rs:129-136`。
- 另有 3 处内联复制域名匹配并直接 `jar.cookies.retain(...)`：
  - `src/auth/register.rs:45-54`
  - `src/auth/hkwxy.rs:45-54`
  - `src/auth/library.rs:53-62`
- `CookieJar` 内部已统一处理过期时间，但各 auth 模块又自行判断 `expired_at.is_some_and(...)`（`auth/ecard.rs:112-124`、`auth/petyxy.rs:111-127`）。

建议在 `state/cookies.rs` 暴露最小 API：

```rust
/// 主机是否匹配 Cookie 域（去掉前导点、大小写不敏感、要求子域边界）
pub fn domain_matches(host: &str, domain: &str) -> bool { /* 现有实现 */ }

impl CookieJar {
    /// 与 URL 主机匹配的未过期 Cookie
    pub fn find_unexpired_for_url(&self, base_url: &str, name: &str) -> Option<&StoredCookie> { ... }

    /// 删除指定主机上指定名称的 Cookie（可选按路径过滤）
    pub fn remove_for_host(&mut self, host: &str, names: &[&str]) { ... }

    /// 删除指定 URL 主机上指定名称的 Cookie
    pub fn remove_for_url(&mut self, base_url: &str, names: &[&str]) { ... }
}
```

- `ecard`、`petyxy` 改为 `use crate::state::cookies::domain_matches;`，Cookie 的查找/清理复用上述方法；`petyxy` 因为同一个 `JSESSIONID` 同时存在 `/pft` 与 `/ggtypt` 两个路径，仍可使用一个带路径谓词的内部辅助或保留其少量路径判断，但不要复制域名匹配。
- 各 `has_session_cookie` 中的 `Url::parse(base_url)?.host_str()` 也统一走 `CookieJar::find_unexpired_for_url`，模块内不再重复解析 URL。
- 顺便修正 `src/auth/one.rs:97-106` 的 `access_token_cookie`：它目前扫描所有 Cookie 中名为 `accessToken` 的项，不检查域名；其余站点的会话查找都按 host 过滤。改为接收 `base_url: &str` 并用 `find_unexpired_for_url`，`providers/one.rs` 传 `one_site.base_url()`。注意有测试调用 `one_auth::access_token_cookie(&jar)`（`tests/balance.rs:140,194`），需要同步更新调用与断言。

#### 3.2.3 通用 CAS 子系统登录流程

9 个模块的登录流程对比如下：

| 子系统 | 会话 Cookie | 登录前清理 | 差异点 |
|---|---|---|---|
| mhub | `JSESSIONID` | 无 | `GET CAS_SERVICE_LOGIN_URL`，`follow_redirects=true` |
| hubs | `JSESSIONID`（+ `XSRF-TOKEN`） | 无 | 无 CAS service URL，直接 `GET {base}/cas/login` |
| hkwxy | `JSESSIONID` | host + 名称 | 要求最终 2xx |
| register | `JSESSIONID` | host + 名称 | 允许 2xx 或 3xx |
| library | `SmartLibraryUserSessionCookie` + 4 个附加名 | host + 名称 | 允许 2xx 或 3xx |
| smartcourse | `fanyamoocs` / `fanyaportal_jsessionid` | 全部同名 Cookie | 只需找到任一未过期 |
| sdhq | 任意 host 下 Cookie | 无 | 移动端 UA；手动单跳且目标 host 匹配才 GET |
| petyxy | `/pft` 下 `JSESSIONID` | `/pft` 与 `/ggtypt` 两个路径的 `JSESSIONID` | 先 `GET /ggtypt/login?service=...` 生成路径会话，再走 CAS |
| ecard | 私有 token Cookie（`synjones-auth`） | `SESSION` / `TGC` / token | 手动重定向 ≤12，从 Location 查询参数取 token |
| one | `accessToken` | 不走 CAS 子系统 | OAuth2 code 换 token，独立模块 `auth/one.rs` |

可以看到，前 6 个（mhub/hubs/hkwxy/register/library/smartcourse）是同一骨架：

```text
清除旧会话 Cookie
  → GET CAS 登录 URL（带或不带 follow_redirects）
  → 检查预期 Cookie 是否存在
  → 缺失则 AuthRequired("<站点> 子系统登录失败，CAS 会话可能已失效") + hint
```

建议新增 `src/auth/subsystem.rs`，只覆盖能自然共用的部分，不强行吞掉特殊流程：

```rust
pub(crate) struct CasLoginSpec<'a> {
    pub display_name: &'a str,           // 用于错误文案："mhub"、"图书馆" 等
    pub base_url: &'a str,
    pub cas_login_url: &'a str,
    pub session_cookie_names: &'a [&'a str],
    pub allow_redirect_status: bool,     // register/library 为 true
}

pub(crate) async fn login_redirecting(
    http: &HttpClient,
    jar: &mut CookieJar,
    spec: &CasLoginSpec<'_>,
) -> Result<(), AppError> {
    // 解析 host → remove_for_host → GET → 状态检查 → 按 cookie 名查找 → 统一错误
}
```

- mhub、hkwxy、register、library、smartcourse 改为声明一个 `CasLoginSpec` 并调用 `login_redirecting`；它们的 `login_at` 保留原签名以兼容 `site.rs`。注意 mhub 当前登录前不清理旧 Cookie，统一 helper 若先清理属于小的行为收紧（与 register/hkwxy 注释中“避免 CAS 已失效时仍被旧 Cookie 误判为登录成功”的意图一致）；若某站点需要严格保持旧行为，可在 spec 上加 `clear_before_login: bool` 开关。
- hubs 的入口是 `{base}/cas/login`，如果 `login_at` 保持只接收 `base_url`，可以保留 10 行专用实现，或在 `site.rs` 侧传入完整 CAS URL；不要为了它破坏 `hubs::site_with` 的现有签名（测试有 4 处调用）。
- sdhq、petyxy、ecard 继续保留各自的 `login_at`（流程确有本质差异），但都复用 3.2.2 的 Cookie 清理/域匹配 helper。
- 报错文案保持站点级差异（`display_name`），不要统一成泛泛的“登录失败”，以免破坏现有测试/用户体验。

#### 3.2.4 `providers/site.rs` 的 `SiteAuth` 分发

`SiteAuth` 枚举有 10 个变体（含 `None`），`ensure_session`（`src/providers/site.rs:309-368`）和 `login`（`370-389`）各有一个 9 分支的 exhaustive match；`ensure_session` 的每个分支都在重复 `if !xxx::has_session_cookie(...) { self.login().await?; }`。

建议做一次小收敛，仍保留枚举（新增站点时编译器强制处理，不用宏/动态分发）：

```rust
impl SiteClient<'_> {
    async fn ensure_session(&mut self) -> Result<(), AppError> {
        if !self.has_session() {
            self.login().await?;
        }
        Ok(())
    }

    fn has_session(&self) -> bool {
        let base = self.base_url().to_owned();
        match self.spec.auth {
            SiteAuth::None => true,
            SiteAuth::Mhub => mhub_auth::has_session_cookie(self.jar, &base),
            // ...
        }
    }
}
```

这样 `ensure_session` 从约 60 行降到 6 行，`has_session` 每个分支一行；`login()` 保持 9 个 `login_at` 调用。不要引入 `Box<dyn Future>` / 函数指针描述符；在 10 个站点的规模下，显式 match 更容易读和排错。

新增站点时的修改点（重构后）：

1. `auth/<site>.rs`：cookie 名/URL 常量 + `has_session_cookie` +（如无特例）调用 `login_redirecting`；
2. `providers/site.rs`：`SiteAuth` 变体、`has_session` 分支、`login` 分支；
3. `providers/<site>.rs`：`site()` / `site_with()` 的 `SiteSpec`；
4. `auth.rs` / `providers.rs` / `app.rs` / `cli.rs` 的模块与命令接线。

比现在少了每个模块里 ~50 行重复的 Cookie/重定向样板。

---

### 3.3 P1：providers 公共解析与 HTTP 调用

#### 3.3.1 HTML 解析 helper

重复点：

- `selector(expr)`：`providers/hkwxy.rs:121-123`、`library.rs:154-156`、`petyxy.rs:142-144`、`register.rs:75-78`、`smartcourse/course.rs:100-103`；另外 `smartcourse.rs:143-154` 和 `mhub/grade.rs:361-364` 内联了同样的 `Selector::parse(...).map_err(...)`。
- `normalized_text(element)`：`hkwxy.rs:125-133`、`mhub/grade.rs:349-357`、`petyxy.rs:146-154`、`register.rs:84-91`（额外过滤图标私有区字符）、`smartcourse.rs:110-118`。

建议新增 `src/providers/html.rs`：

```rust
use scraper::{ElementRef, Html, Selector};
use crate::error::AppError;

/// 解析 CSS 选择器；`context` 用于保留各站点原有错误前缀（如 "成绩页面"）
pub(crate) fn selector(expr: &str, context: &str) -> Result<Selector, AppError> {
    Selector::parse(expr)
        .map_err(|e| AppError::upstream(format!("{context} HTML 解析失败：{e}")))
}

/// 将元素文本折叠为单空格分隔的显示文本
pub(crate) fn normalized_text(element: ElementRef<'_>) -> String { ... }

/// 去除控制字符与图标字体私有区字符后再折叠空白
pub(crate) fn normalized_text_without_icons(element: ElementRef<'_>) -> String { ... }
```

替换后各文件只保留站点特有的选择器表达式与字段映射；`register.rs` 用 `normalized_text_without_icons`，其余用 `normalized_text`。注意保留原错误文案前缀（通过 `context` 传入），避免已有错误信息断言漂移。

#### 3.3.2 `providers/one.rs` 内部去重

`src/providers/one.rs` 没有使用 `SiteClient`，这是合理的：one 使用 OAuth2 `accessToken`（Cookie + `Authorization: Bearer`），并且业务码 `401/403` 在 JSON 体内也要视为登录失效，与 CAS 子系统“跳登录页/401”模型不同。**不要把 one 强行塞进 `SiteClient`**，但可以在 `one.rs` 内提取一个小 helper，消除 `fetch_scene_id`（137-189）与 `fetch_balance_with_token`（191-245）中约 50 行的重复：

```rust
async fn post_one_json<T: DeserializeOwned>(
    client: &HttpClient,
    jar: &mut CookieJar,
    one_site: &OneSite,
    path: &str,
    access_token: &str,
    extra_headers: &[(&str, &str)],
    context: &str,
) -> Result<T, AppError>
```

它集中处理：构造 `Referer` / `Authorization` / `Accept` / `Content-Type` / `X-Requested-With` 与额外头；HTTP 401/403 → `AuthRequired`；非 2xx → `Upstream`；响应体首个非空白字节为 `<` → `AuthRequired`；最后交给调用方解析 `{ code, msg, data }` 并调用一个共用 `ensure_code`。其中“响应体以 `<` 开头”的判定可以直接复用 `providers/site.rs::looks_like_markup`（把该函数改为 `pub(crate)` 即可，`site.rs:463-467`）。

`auth/one.rs` 中 `exchange_code`（162-199）与 `fetch_my_info_at`（224-264）也重复“2xx 检查 → JSON 解析 → `code != 200` 报错”，可以抽一个局部 `parse_one_response<T>(body, context) -> Result<T, AppError>`；这只是模块内 20 行 helper，不跨层。

#### 3.3.3 其他可选的共享

- **hkwxy JSON 请求**：`providers/phone.rs:8-11,42-54` 与 `providers/lost.rs:10-13,93-107` 都构造 `Content-Type: application/json;charset=UTF-8`、`Accept: application/json, text/plain, */*`、`X-Requested-With`、`Referer` 并调用 `site.post_json`。在 `providers/hkwxy.rs` 增加 `pub(crate) async fn post_portal_json<T: DeserializeOwned>(site: &mut SiteClient<'_>, path: &str, body: &str) -> Result<T, AppError>`，把请求头顺序和 `PORTAL_PATH` 收在一处；`phone`/`lost` 只负责构造业务 body 与解析结果。
- **响应信封**：`one`（`BalanceResponse` / `SceneResponse` / `TokenResponse` / `MyInfoResponse`）、`ecard`（`TurnoverResponse`）、`inqseat`（`ApiResponse<T>`）都是 `{ code, msg, data }`，但成功码不同（200 / 0），`library` 使用 `{ code, info, result }`，`sdhq` 是 XML `resultInfo`。**不建议**为它们抽一个泛化 `ApiEnvelope` 并塞进所有解析路径；收益只有约 20 行，反而隐藏各接口错误语义。可只做局部 `one.rs` helper（见上）。
- **`Numberish` 反序列化**：`providers/mhub/free_room.rs:38-66` 与 `providers/hubs/schedule.rs:119-145` 各自定义 `Numberish { Number, String, Null }` 与 flexible u32 反序列化器（一个返回 `Option<u32>`，一个空值返 0）。可在 `common/serde_helpers.rs`（或 `common/de.rs`）提供共享枚举与两个薄封装：`deserialize_optional_u32`、`deserialize_u32_or_zero`。`hubs/schedule.rs` 的 `Boolish` / `StringOrNumber` 属于该接口特有，保留即可。
- **`sdhq` XML 列表默认值**：`get_areas` / `get_buildings` / `get_rooms` 里重复 `unwrap_or(AreaInfoList { items: Vec::new() })` 之类，给各列表结构 `#[derive(Default)]` 后用 `unwrap_or_default()` 即可，属顺手清理。

---

### 3.4 P2：小型重复、死代码与一致性

| 项目 | 证据 | 建议 |
|---|---|---|
| `format_time` 3 份 | `app/bill.rs:51-61`、`app/lost.rs:48-58`、`app/register.rs:35-45`，格式完全一致 | 在 `common/time.rs` 增加 `pub fn format_datetime(value: DateTime) -> String`（空格分隔 `YYYY-MM-DD HH:MM:SS`），三处调用；现有输出不变 |
| “空值显示 `-`” helper 多处 | `app/exam.rs:52-54`、`schedule.rs:83-89`、`library.rs:46-52`、`lost.rs:60-62`、`sport.rs:40-46`、`bill.rs:84-86`、`course.rs:38-44`、`grade.rs:66-75`、`free_room.rs:113-120`、`seat.rs:139-141` | 可选：新增 `app/format.rs`（或 `common`）提供 `pub(crate) fn text_or_dash(value: Option<&str>) -> String`。只合并完全同型的 `Option<String> → "-"`，不要为 `Option<u32>` / 单位后缀等造泛型 trait |
| JSON 文件读写重复 | `config.rs:34-60` 与 `auth/store/file.rs:26-53` 都处理“文件不存在/全空白 → 默认值、解析失败带路径、to_vec_pretty + write_atomic” | 在 `config` 下增加私有/公共小函数 `read_json_or_default<T: DeserializeOwned + Default>(path) -> Result<T, String>` 与 `write_json_pretty<T: Serialize>(path, &T) -> Result<(), String>`；`load_config` / `save_config` / `FileStore` 共用，错误映射留在各自层（`AppError::config` / `StoreError::Backend`） |
| 颜色判定双份 | `console.rs:51-54` 的 `color_allowed`；`output/theme.rs:142-148` 又实现 `no_color_env` / `term_is_dumb`；`Theme::resolve` 重新读环境变量，而 `Caps.color_allowed` 只在 `logger.rs:156` 使用 | 让 `Theme::resolve` 使用 `console::caps().color_allowed`（或把 `color_allowed` 作为参数传入 `resolve(no_color, is_terminal, color_allowed)`），删除 `theme.rs` 的两份环境变量函数；`NO_COLOR` / `TERM=dumb` 规则只保留在 `console.rs` |
| `console::init` 冗余 | `main.rs:9` 调用 `let _ = console::init();`，但 `caps()` 本身是 `LazyLock`，返回值被丢弃 | 删除 `init()` 或让 `main` 直接调用不丢弃返回值；保留 `caps()` 按需初始化即可 |
| `write_png` 绕过原子写 | `app/auth.rs:85-95` 用 `create_dir_all + fs::write`；`docs/architect/README.md` 约束“写文件统一通过 `write_atomic`” | 改为 `app_paths::write_atomic(path, png)`，并把 I/O 错误包装成 `AppError::config`；行为保持（目录自动创建，内容一致） |
| `LoginData` / `StatusData` 重复 | `app/auth/data.rs:12-32` 两个结构体字段相同，`76-104` 只是卡片标题不同 | 合并为一个 `SessionInfoData { expired_at, user_info }`，`into_card(self, title, subtitle)`（或两个构造入口），保留现有卡片条目顺序断言 |
| `SiteSpec` header 合并陷阱 | `providers/site.rs:404-413`：`if let Some(dynamic) = header_builder { ... } else { default_headers }`，同时设置两者时默认头被静默丢弃 | 改成先追加 `default_headers`，再追加动态头，最后 `post_content_type` 与调用方 headers；当前无站点同时使用两者，属防御性修正，不影响现有行为 |
| `HttpResponse::final_url` 未使用 | `state/http.rs:30` 定义、`184-189` 赋值，但全仓库无读取 | 确认无后续计划后删除；或保留并在需要判断最终落地 URL 的地方使用（如 dump 元数据） |
| `auth::one::access_token_cookie` 未按域过滤 | `auth/one.rs:97-106` 只按名称找 | 见 3.2.2，改为按 `ONE_BASE_URL` 主机查找，与其余站点一致 |
| 电费配置读取重复 | `app/balance.rs:107-109` 直接读 `config.balance.electricity`；`app/balance/electricity.rs:44-50` 另有 `load_electricity_config()` 返回 `not_configured_error` | `balance.rs` 若需要“未配置则显示未配置”，可让 `electricity.rs` 暴露 `Option<ElectricityConfig>` 的单次加载函数（如 `load_optional_electricity_config()`），两者共用，错误语义留在调用处 |
| `auth login` 直接写 stderr | `app/auth.rs:49-51,61,124` 的二维码、等待提示和“获取用户信息失败”警告都是 `eprintln!`，不区分 `--json` | 与重构解耦的独立小修：若要保持“`--json` 下 stderr 只输出错误 JSON 信封”的契约，应把警告交给 `tracing` 或仅在非 JSON 模式打印；`--json` + TTY 时 `auth login` 仍会向 stderr 输出二维码文本 |

---

### 3.5 P2：测试辅助收敛

`tests/` 的重复集中在内联的 mock 与 CLI 启动器：

- `fn hust(home: &Path) -> Command` 有 7 份：`balance.rs:39`、`cli_auth.rs:6`、`electricity.rs:38`、`exam.rs:58`、`free_room.rs:57`、`grade.rs:41`、`schedule.rs:72`。新增 `tests/common/cli.rs` 提供 `pub fn hust(home: &Path) -> Command`。
- `insert_session_cookie` 变体 9 份 + `schedule.rs:55` 的 `insert_cookie` 1 份，差别只是 `name` / `path`。新增 `tests/common/cookies.rs`：
  ```rust
  pub fn insert_cookie(jar: &mut CookieJar, base_url: &str, path: &str, name: &str, value: &str)
  ```
- 登录 mock 整段复制：
  - `mount_hkwxy_login` 3 份完全相同（`lost.rs:12`、`net.rs:11`、`phone.rs:12`）；
  - `mount_mhub_login` 3 份（`exam.rs:17`、`free_room.rs:16`、`grade.rs:20`），仅 `redirectUrl` 参数与 `HttpOnly` 属性略有差别；
  - `mount_smartcourse_login` 2 份完全相同（`course.rs:13`、`homework.rs:12`）。
  在 `tests/common/sites.rs` 按站点提供参数化 helper（例如 `mount_mhub_login(server, redirect_url, cookie)`、`mount_hkwxy_login(server)`、`mount_smartcourse_login(server)`）；各测试文件只保留业务接口的 mock。
- `tests/common/app_paths.rs` 复制了库内 `src/config/app_paths.rs` 的测试目录探测与 `test.json` 记录逻辑（34-47、49-62、64-112 行）。这是集成测试拿不到库内 `#[cfg(test)]` 代码导致的边界：如果希望消除，可在库中提供 `#[doc(hidden)] pub mod testing`（非 `cfg(test)` 编译，仅暴露 `test_home()` / 路径探测），否则保留并在 `tests/common/app_paths.rs` 注释里说明“与库内保持同步”。优先级低于前两项。

---

## 4. 不建议做的抽象

1. **不引入 `Provider` trait / 站点插件注册表**。各站点的请求头、响应类型（JSON/HTML/XML）、错误判定差异很大；`roadmap.md` 也明确“不为通用 provider trait 而提前重构”。当前 `SiteClient + SiteSpec + 每站点模块` 已经是恰当的边界。
2. **不把 `auth/` 与 `providers/` 合并成一个大模块**。`auth` 管 CAS/OAuth2/凭据，`providers` 管业务接口与解析；`SiteClient` 是二者唯一的协作面，保持这条线清晰。
3. **不把 `one` 塞进 `SiteClient`**。OAuth2 accessToken + 业务码 401/403 的模型与 CAS 子系统会话不同；强行统一会引入额外分支和隐式行为。
4. **不统一 `cli` 的 `id()` / `source()` 为宏或字符串映射表**。每个子命令自己返回稳定 ID 是 `docs/dust/output-opinions.md` 的既定决策，且 clap 枚举本身需要逐项列出；保持显式。
5. **不合并 `output::{Card,Table,Hint}` 或 `Prompt`**。它们分别是静态结果渲染与有状态交互输入，`interactive.md` 已明确边界。
6. **不把所有 HTML 解析抽象成“按表头定位”的通用表格解析器**。每个页面的 DOM 结构是协议事实；只共享 `selector` / `normalized_text` 这类无业务含义的工具。
7. **不改 JSON 信封字段、错误文案、退出码**。上述重构均为纯内部整理；输出契约由现有 `tests/` 黑盒断言保护。

---

## 5. 推荐实施顺序与验收

按分支拆分为 4 个独立 PR（分支命名遵循 `docs/standards/Git.md`）：

| 顺序 | 分支建议 | 内容 | 主要验收 |
|---|---|---|---|
| 1 | `refactor/app-session` | 3.1 `app::Session`；同步简化 `auth::status` 的加载错误 | `cargo test`（现有测试零改动通过）；`src/app` 中“未登录”文案只剩 1 处 |
| 2 | `refactor/auth-cookies` | 3.2.1 删除 9 个 `login()`；3.2.2 Cookie helper 下沉；`auth/one.rs` token 查找按域 | `tests/one.rs` / `tests/balance.rs` 同步调用更新；`grep "fn domain_matches" src` 只剩 `state/cookies.rs` |
| 3 | `refactor/auth-subsystem` | 3.2.3 CAS 子系统 helper；3.2.4 `site.rs` 的 `has_session` 收敛 | 各站点集成测试（`tests/{exam,free_room,grade,net,lost,phone,register,library,course,homework,sport,bill,electricity,schedule}.rs`）全部通过 |
| 4 | `refactor/provider-helpers` | 3.3 HTML / one / hkwxy / serde helper；3.4 各项；3.5 测试 helper | `just lint <target>` + `just test <target>`；文档更新 `docs/architect/README.md` 的目录表与“新增能力清单”（`auth/*::login` 已删除、`Session`/`subsystem`/`html` 职责） |

说明：

- 项目检查入口是 `just lint <target>`（`cargo fmt --check`、`cargo clippy` 及脚本检查）与 `just test <target>`（会先运行 `scripts/codegen.py` 生成构建信息，再跑 `cargo test`）。纯重构 PR 不需要新增测试；现有 20 个集成测试文件已覆盖所有命令的成功/认证失效/解析失败路径。
- 第 3 步是唯一需要逐站点核对行为差异的一步：先做 6 个通用站点，保留 sdhq / petyxy / ecard 的显式流程；每个站点迁移后单独跑对应集成测试，避免一次性改动全部站点。
- 完成后建议在 `docs/architect/README.md` 中补一节“模块职责边界”，明确：
  - `app/session.rs`：会话生命周期与 Cookie 回写；
  - `auth/subsystem.rs`：可复用 CAS 子系统登录；
  - `state/cookies.rs`：域匹配与按名清理的唯一实现；
  - `providers/html.rs`：HTML 选择器与文本归一化工具。
