# 贡献指南

感谢参与 `hust-cli` 的开发与改进。本文说明参与方式、开发流程、验证要求与协议约束。提交 Issue 或 Pull Request 前，请先阅读本文与 [Git 工作流规范](docs/standards/Git.md)。

## 协作平台

- 规范仓库：<https://github.com/bytecascade-Lee/hust-cli>
- Issue、Pull Request、安全报告均在 GitHub 提交。
- CNB 是只读镜像，不接受贡献；Issue 入口会引导至 GitHub。
- 校内 GitLab 后续接入，仅作为源码镜像，不发布 Release 产物，也不作为协作入口。

## 开发环境

需要准备：

- Rust 工具链（stable）及目标平台标准库；
- [uv](https://docs.astral.sh/uv/)：Python 脚本与构建工具管理；
- [pnpm](https://pnpm.io/)：构建与签名工具（`tauri-cli`，依赖位于 `web/tauri/`）；
- [just](https://just.systems/)：本地任务入口。

首次克隆后执行：

```bash
just setup
just doctor
```

`just setup` 会准备依赖并写入仓库级 Git 配置；`just doctor` 只读检查环境，不修改仓库。

## 分支与提交

1. 始终从最新 `develop` 创建临时分支：

   ```bash
   git checkout develop
   git pull --ff-only github develop
   git checkout -b feat/your-feature
   ```

2. 分支命名使用 `<type>/<简述>`：`feat`、`fix`、`refactor`、`docs`、`test`、`chore`。
3. 提交信息格式为 `<type>(<scope>): <中文简述>`，正文说明修改原因。完整规则见 [Git 工作流规范](docs/standards/Git.md) 第七章。
4. 通过 Pull Request 合并到 `develop`，合并方式必须为 **Merge commit**，不得使用 Squash 或 Rebase。
5. 不得直接向 `develop` 或 `master` 提交，不得改写公共分支历史。
6. 本仓库不设 `hotfix` 分支。线上缺陷先在 `develop` 修复，再随下一个 patch 版本发布。

## 本地验证

常用命令：

```bash
# 生成构建信息并运行程序
just dev x86_64-pc-windows-msvc -- info

# 格式化 Rust 与脚本代码
just format

# 应用 Rust 与脚本的安全自动修复（不包含格式化）
just fix x86_64-pc-windows-msvc

# 运行所有只读检查（格式、lint、类型）
just lint x86_64-pc-windows-msvc

# 运行测试
just test x86_64-pc-windows-msvc
```

`<target>` 替换为当前平台对应的 Rust 目标三元组，例如 `x86_64-pc-windows-msvc`、`x86_64-unknown-linux-gnu`、`aarch64-apple-darwin`。提交 PR 前至少应通过当前平台的 `just lint` 与 `just test`。

## 代码与架构约定

- 架构边界、分层与扩展方式见 [docs/architect/README.md](docs/architect/README.md)。
- 各校园系统的协议、会话流转与响应格式见 [docs/architect/protocol.md](docs/architect/protocol.md)。
- 不得臆造端点、字段或请求头。未确认的协议细节应标注待确认，并附抓包或夹具依据。
- 新增业务能力应以独立模块接入，保持 `app`（编排）、`providers`（协议与数据）、`output`（渲染）边界清晰。
- 涉及加密、签名、会话或解析的修改，必须提供对应测试；无法离线验证的部分应在 PR 中说明真机验证情况。
- 响应解析先判别响应类型（JSON、HTML、XML、登录页），不得默认假设 JSON。
- 人读输出与 `--json` 输出共享同一数据结构；两者语义必须一致，JSON 字段变更需同步更新文档与测试。

## 测试与夹具

- 离线响应夹具位于 `resources/tests/`，使用方式见该目录的 `README.md` 与 `app/cli/tests/common/fixtures.rs`。
- 测试不得访问真实校园网络，不得依赖真实账号。
- 运行测试会在 `data/tests/test-<uuid[..8]>/` 下生成测试数据，该目录被忽略且不会自动删除。
- 新增夹具必须脱敏：不得包含真实 Cookie、TGC、JSESSIONID、accessToken、学号、姓名、手机号、房间号、银行卡号或其他个人信息。
- 使用 `--dump-dir` 或 `HUST_CLI_DUMP_DIR` 采集响应后，提交前必须逐文件检查并脱敏；产物不得直接提交到仓库。
- 测试用例应覆盖成功路径与关键失败路径，避免只断言命令返回成功。

## Issue 与 Pull Request

提交 Issue 前：

- 搜索已有 Issue，避免重复报告。
- 使用对应模板填写复现步骤、期望行为、环境信息与脱敏输出。
- 不得在公开 Issue 中粘贴 Cookie、凭据文件、完整抓包或任何个人身份信息。

提交 Pull Request 前确认：

- [ ] 改动范围聚焦，与 Issue 目标一致
- [ ] 已通过 `just lint <target>` 与 `just test <target>`
- [ ] 新增或修改行为有对应测试与文档
- [ ] 涉及协议或夹具的变更已脱敏，且不含个人信息
- [ ] PR 标题符合提交信息规范，描述写明动机、影响面与验证方式
- [ ] 合并目标分支为 `develop`，合并方式为 Merge commit

## 安全问题

不要通过公开 Issue 报告安全漏洞。报告方式与范围见 [SECURITY.md](SECURITY.md)。
