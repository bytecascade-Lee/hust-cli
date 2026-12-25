# 项目 Git 工作流规范

> 本文档规定本仓库的分支模型、命名、合并与发布规则，所有参与者（含自动化）均应遵守。
> 文件位置：`docs/standards/Git.md`。
> 本仓库远程名为 `github`。新克隆默认的 `origin` 由 `just setup` 改为 `github`。

---

## 一、仓库事实

| 项目 | 值 |
|:-----|:---|
| 规范仓库 | `bytecascade-Lee/hust-cli` |
| **默认分支** | **`develop`** |
| 生产分支 | `master` |
| **远程名** | **`github`** → `git@github.com:bytecascade-Lee/hust-cli.git` |
| CNB 镜像 | `ordinary-glory/hust-cli`，由 GitHub Actions 单向同步 |
| 校内 GitLab | 后续接入，仅作源码镜像，不发布 Release 产物 |
| 协作平台 | Issue、Pull Request、安全报告统一在 GitHub 进行 |
| 发布方式 | 在 `master` 打 `vX.Y.Z` tag，推送后由 CI 构建、签名、发布 |
| 合并方式 | **只允许 Merge commit** |

分支模型为单向汇入：

```text
master        生产 / 发布线，只接受 develop 的合并
  ↑
develop       日常集成线（默认分支），所有功能在此汇合
  ↑
feat/…        临时分支，合并后立即删除
```

### 1.1 平台分工

- **GitHub** 是唯一规范仓库与协作入口。Issue、Pull Request、安全报告均在 GitHub 提交。
- **CNB** 是 GitHub 的单向只读镜像，由 `sync-mirrors` 工作流强制同步。不得以 CNB 为长期开发或发布来源；CNB 上的 Issue 入口仅用于引导用户前往 GitHub。
- **校内 GitLab**（`git.hust.edu.cn`）后续接入，仅同步源码，不发布 Release 产物。学校平台访问通常需要登录，且无法为公开客户端提供稳定、免登录的自动更新源，因此发布与更新清单不迁移到 GitLab。

### 1.2 本地配置

`just setup` 会将以下配置写入 **仓库级** Git 配置，新机器克隆后执行一次即可：

| 键                            | 值        | 作用                                        |
|:------------------------------|:----------|:--------------------------------------------|
| `pull.ff`                     | `only`    | 拉取只允许快进，需要合并时由人显式决定      |
| `branch.develop.mergeOptions` | `--no-ff` | `develop` 上的合并必须产生合并提交          |
| `branch.master.mergeOptions`  | `--no-ff` | `master` 上的合并必须产生合并提交           |
| `core.quotepath`              | `false`   | 中文路径不转义成八进制串                    |
| `fetch.prune`                 | `true`    | 远程已删除的分支在 fetch 时一并清理本地引用 |
| `blame.ignoreRevsFile`        | `.git-blame-ignore-revs` | blame 跳过纯格式化提交         |
| `blame.markIgnoredLines`      | `true`    | 标出被忽略的提交行                          |
| `blame.markUnblamableLines`   | `true`    | 标出无法归属的行                            |

`pull.ff=only` 约束命令行 `git pull`：只允许快进，分叉时直接报错，由人显式决定合并方式。

**合并提交只约束 `develop` 与 `master`，不使用全局 `merge.ff=false`。** 全局开关会强制所有分支产生合并提交，影响面过大；`branch.<name>.mergeOptions` 将约束收窄到两条长期分支。也不得改用 `merge.ff=only` 或 `--ff-only`，否则会静默丢弃分支合并记录。

`just setup` 同时负责远端归一：确保规范仓库存在名为 `github` 的远端，并将 `develop`、`master` 的上游指向 `github`。CNB 与校内 GitLab 镜像不作为本地协作远端配置。

---

## 二、核心原则

### 原则 1：公共分支永不变基

`master` 与 `develop` 的历史 **绝对不可改写**。禁止对它们执行 `rebase`、`commit --amend` 后强推、`reset` 后强推。发现公共分支历史需要修正时，只能通过新的提交（`git revert`）向前修复。

### 原则 2：临时分支在推送前可自由整理

尚未推送到远程的临时分支，可以执行 `rebase`、`commit --amend` 或整理本地提交。**一旦推送，不得再变基**；确需改写时，只能使用 `--force-with-lease`，不得使用 `--force`。

### 原则 3：禁止压缩合并

一律使用 `git merge --no-ff`。构建信息中的 `commit_count` 来自 `git rev-list --count HEAD`，Squash 会破坏提交计数与历史追溯。

### 原则 4：单向汇入，发布提交不回灌

`develop → master` 是唯一方向。**`master` 上由发布产生的合并提交不得合回 `develop`**（禁止 back-merge）。

### 原则 5：不直接向公共分支提交

`master` 与 `develop` 只接受合并，不接受直接 `commit`。

---

## 三、分支命名

### 3.1 核心分支（长期存在）

| 分支      | 用途                 | 说明                                                                      |
|:----------|:---------------------|:--------------------------------------------------------------------------|
| `master`  | 生产 / 发布线        | 固定名，不可删除                                                          |
| `develop` | 日常集成线、默认分支 | 固定名，不可删除                                                          |

本仓库不设 `hotfix/*` 分支。线上缺陷按正常修复流程进入 `develop`，再发布下一个 patch 版本，详见 §五。

### 3.2 临时分支

| 场景                           | 格式                   | 示例                                      |
|:-------------------------------|:-----------------------|:------------------------------------------|
| 默认（本地开发、单人协作）     | `<type>/<简述>`        | `feat/grade-semester`                     |
| 多人协作，需要区分归属         | `<name>/<type>/<简述>` | `bytecascade-Lee/feat/grade-semester`     |

- `<type>` 取值：`feat`、`fix`、`refactor`、`docs`、`test`、`chore`。
- `<name>` 建议使用 GitHub 用户名，协作者同样加前缀区分。
- `<简述>` 使用 kebab-case 英文，2~5 个词；不使用中文、空格、下划线或 `#`。

分支名只用于标识归属，不是权限边界。单人开发使用扁平格式即可。

### 3.3 分支生命周期

| 分支                 | 何时删除                                                                        |
|:---------------------|:--------------------------------------------------------------------------------|
| 临时分支             | 合并进 `develop` 后立即删除（本地 + 远程）                                      |
| `master` / `develop` | 永不删除                                                                        |

> 删除远程分支前确认 PR 已合并。PR 的 head 分支一旦删除，该 PR 将无法重新打开。

---

## 四、标准开发流程

### 4.1 创建分支

```bash
# 始终从最新的 develop 起
git checkout develop
git pull --ff-only github develop
git checkout -b feat/grade-semester
```

`--ff-only` 是安全阀：本地若存在独有提交，命令直接报错，不会生成隐式合并提交。

### 4.2 开发与提交

```bash
git add .
git commit -m "feat(grade): 支持按学期查询成绩"
```

提交信息规范见 §七。允许分多次提交，每个提交应保持语义单一。

### 4.3 同步最新的 develop

**未推送的分支**：直接变基，保持线性历史。

```bash
git fetch github develop
git rebase github/develop
```

**已推送的分支**：只能合并，禁止变基。

```bash
git fetch github develop
git merge github/develop -m "Merge branch 'develop' into feat/grade-semester"
```

### 4.4 冲突处理

```bash
git status

# 手工解决冲突后标记为已解决
git add <file>

# 变基途中
git rebase --continue
# 或放弃变基
git rebase --abort

# 合并途中
git commit
# 或放弃合并
git merge --abort
```

解决冲突时不得为消除冲突而删除对方改动；确需丢弃时，必须在提交信息中说明原因。

### 4.5 合并回 develop

```bash
git checkout develop
git pull --ff-only github develop
git merge --no-ff feat/grade-semester -m "Merge branch 'feat/grade-semester' into develop"
git push github develop

# 清理
git branch -d feat/grade-semester
git push github --delete feat/grade-semester
```

通过 Pull Request 合并时，同样必须选择 **Merge（Create a merge commit）**，不得选择 Squash 或 Rebase。

---

## 五、线上缺陷处理

本仓库不设 `hotfix` 分支，也不使用 `master → develop` 的 cherry-pick 回摘流程。理由如下：

- `hotfix` 通常从 `master` 拉出，其祖先链包含发布合并提交；合回 `develop` 会把发布线历史带入集成分支。
- 使用 `cherry-pick` 回摘会留下内容相同但提交不同的两份变更，长期增加历史分叉与合并理解成本。
- 本项目为 CLI 工具，版本发布以单线推进为主，滚动发布比双线维护更可控。

线上缺陷按以下流程处理：

1. 在 `develop` 上创建 `fix/<简述>` 分支并修复，补充对应测试。
2. 以 `--no-ff` 合并回 `develop`。
3. 发布周期成熟后，将 `develop` 合入 `master`，打下一个 patch 版本 tag。

若当前 `develop` 存在其他未就绪改动，应先评估是否可一起发布；不得从 `master` 单独拉出修复分支并跳过 `develop`。任何线上修复都必须最终进入 `develop`，保证集成分支与发布内容一致。

---

## 六、版本发布

### 6.1 版本号规范

- 严格语义化版本：`MAJOR.MINOR.PATCH`，可选预发布段 `-alpha.N`、`-beta.N`、`-rc.N`。
- tag 形如 `v0.2.0`，带 `v` 前缀。
- 构建元数据（`+build`）不进入 tag，`prepare` 阶段会将其擦除。

**版本号不长期写入仓库文件。** `pyproject.toml`、`Cargo.toml`、`package.json` 中的版本号保持占位值 `0.1.0-dev`；发布构建由 `scripts/build.py -v <version>` 在构建期间临时写入版本文件，结束后还原。因此本仓库不存在“提升版本号”的提交，只存在“打 tag”。

tag 由 `just bump` 生成，基准是仓库中最大的 `v*` tag：

| 命令 | 结果 |
|:-----|:-----|
| `just bump major` / `minor` / `patch` | 升对应位；预发布态毕业到基线版本 |
| `just bump prerelease` | 稳定版 → `alpha.1`；`alpha` → `beta`；`beta` → `rc`；`rc` 为最后一档 |
| `just bump prerelease --serial` | 同档进号：`alpha.1` → `alpha.2` |
| `just bump prerelease --base minor` | 从稳定版进入预发布时改用下一个 minor 作为基线 |

`--dry-run` 只打印将要创建的 tag 并执行前置检查，不创建 tag。`just bump` 只创建 tag，不推送。

前置条件任一不满足即拒绝执行：

- 当前位于 `master`（detached HEAD 视为失败）；
- 已跟踪文件无未提交改动；
- 本地 `master` 与 `github/master` 一致；
- 目标 tag 不存在；
- 仓库存在可解析的历史 `v*` tag。

当前仓库尚无历史 tag；首次发布需先在 `master` 上人工创建首个版本 tag，后续版本沿用 `just bump` 推算。

### 6.2 发布前检查

- [ ] `develop` 上目标功能已全部合入，工作区干净
- [ ] `just check <target>`、`just test <target>` 通过
- [ ] `RELEASE_NOTES.md` 已新增本版本章节：`## X.Y.Z {#...}`，面向用户，只写可感知变化
- [ ] `CHANGELOG.md` 已新增本版本章节：`## X.Y.Z {#...}`，记录内部变更
- [ ] `master` 上尚无同名 tag

CI 的非草稿发布要求 `RELEASE_NOTES.md` 中存在对应版本章节，且章节唯一、非空；缺少文件或章节会导致发布失败。全部版本章节使用 `## <版本号>` 开头，章节之间以 `##` 分隔。

### 6.3 发布步骤

```bash
# 1. 发布文档走临时分支，不直接向 develop 提交
git checkout develop
git pull --ff-only github develop
git checkout -b docs/release-notes
# 修改 RELEASE_NOTES.md、CHANGELOG.md
git add RELEASE_NOTES.md CHANGELOG.md
git commit -m "docs(release): 准备 v0.2.0 发布说明"
git checkout develop
git merge --no-ff docs/release-notes -m "Merge branch 'docs/release-notes' into develop"
git push github develop
git branch -d docs/release-notes

# 2. develop 合入 master
git checkout master
git pull --ff-only github master
git merge --no-ff develop -m "release: 发布版本 v0.2.0"
git push github master

# 3. 在 master 最新提交上生成 tag，再推送触发 CI
just bump patch --dry-run
just bump patch
git push github v0.2.0
```

顺序不可交换：先推送 `master`，再执行 `just bump`（后者校验本地 `master` 与 `github/master` 一致）；先有提交，再打 tag。版本号由 tag 决定，不修改仓库中的版本文件。

### 6.4 CI 行为

tag 推送后，`release.yaml` 依次执行：

| 阶段 | 内容 |
|:-----|:-----|
| `prepare` | 校验版本号、生成发布矩阵 |
| `build` | 按矩阵构建并打包 6 个目标产物，生成校验与清单 |
| `release` | 鉴权、发现产物、生成发布清单，向 GitHub 与 CNB 发布 |

GitHub 与 CNB 会发布完整产物与更新清单；校内 GitLab 后续接入时不发布 Release 产物与更新清单。

不得使用本地 `cargo build` 的产物手工上传发布。

### 6.5 构建失败或发布异常

**约定：tag 一经推送不再移动，也不复用该版本号；修复后发布下一个 patch 版本。**

不移动 tag 的原因：

- 已 fetch 旧 tag 的机器不会同步 `git tag -f` 的结果，同名 tag 会指向不同提交；
- Release 与附件绑定在 tag 上，重传可能留下半套产物；
- 更新器按语义化版本比较，同版本不同二进制会导致客户端不再拉取更新。

处理步骤：

1. 按 §五 在 `develop` 上修复，补充文档。
2. 将未成功发布版本的内容并入下一个版本的 `RELEASE_NOTES.md` 章节，并在开头注明包含原版本内容。
3. `CHANGELOG.md` 保留原版本章节并标注“未发布（构建失败）”。
4. 合入 `master` 后使用 `just bump patch` 打下一个版本。
5. 失败版本的裸 tag 保留即可，无需删除。

### 6.6 发布后

- 确认 GitHub Release 与 CNB Release 均生成，产物齐全。
- **不得将 `master` 合回 `develop`。**

---

## 七、提交信息规范

格式：

```text
<type>(<scope>): <中文简述>

- 要点一
- 要点二
```

- **type**：`feat`、`fix`、`refactor`、`docs`、`test`、`chore`、`perf`、`build`、`ci`。
- **scope 必填**，使用模块或目录名：
  - Rust：`auth`、`balance`、`exam`、`schedule`、`grade`、`output`、`config`、`state`、`common`
  - 脚本：`build`、`release`、`codegen`、`test`、`setup`
  - CI / 仓库配置：`ci`、`deps`、`docs`
- **简述与正文使用中文**，type 与 scope 保持英文。
- 正文逐条使用 `-`，说明 **为什么** 修改，而不是罗列改动文件。
- 破坏性变更加 footer：`BREAKING CHANGE: <影响说明>`。

示例：

```text
fix(balance): 余额请求补充 sceneId 请求头

- one.hust 校园卡接口要求携带当前首页场景 ID
- 缺少该请求头时服务端返回 403，会被误判为登录失效
```

---

## 八、Pull Request 与合并方式

### 8.1 合并方式

GitHub 仓库关闭 Squash 与 Rebase 合并，仅保留 **Merge commit**：

| 方式 | 结论 | 原因 |
|:-----|:-----|:-----|
| Create a merge commit | 唯一允许 | 保留完整历史与提交计数 |
| Squash and merge | 禁用 | 提交被压缩，`rev-list --count` 失真 |
| Rebase and merge | 禁用 | 改写提交哈希，合并记录不可追溯 |

PR 标题遵循 §七 的提交信息格式；描述应写明动机、影响面与验证方式。

### 8.2 自动化 PR

Dependabot 等自动化 PR 同样遵守本规范：

- base 为默认分支 `develop`；
- 合并方式为 Merge commit，不得 Squash；
- 不得手工编辑自动化 PR 的分支或强制改写其提交。

---

## 九、提交计数与构建号

`git rev-list --count HEAD` 是构建元数据中的 `commit_count`，用于诊断与构建信息展示。它不是语义化版本号，不得用于推导版本。

构建元数据形如 `<ref_name>.<计数>.<短哈希>`：分支构建使用分支名，tag 构建与 detached HEAD 记为 `detached`，本地构建使用当前分支名。

---

## 十、错误恢复

| 场景 | 处理 |
|:-----|:-----|
| 在 `develop` 上误提交，尚未推送 | `git reset --soft HEAD~1` 撤回提交、保留改动，转移到临时分支重新提交 |
| 在公共分支误提交，已推送 | `git revert <sha>` 生成反向提交；绝不 force push |
| 临时分支 rebase 后无法推送 | 确认无他人依赖后使用 `git push --force-with-lease`；公共分支禁止 |
| tag 打错但未推送 | `git tag -d vX.Y.Z` 后重新打 |
| tag 已推送、构建失败且无 Release | 不删除 tag，按 §6.5 发布下一个 patch 版本 |
| tag 已推送、Release 已生成 | 不删除 tag，发布下一个 patch 版本并在发布说明中注明 |
| 误将 `master` 合入 `develop` | 使用 `git revert -m 1 <merge-sha>` 撤销，不得 reset |
| 误删 PR 的 head 分支 | 无法恢复原 PR；重建分支后新开 PR |

---

## 十一、不应提交的内容

以下路径不纳入版本控制，禁止使用 `git add -f` 强制提交：

| 路径 | 原因 |
|:-----|:-----|
| `data/` | 运行期数据、测试记录、日志与本地凭据 |
| `release/` | 本地发布产物与 CI 日志归档 |
| `assets/` | CI 构建产物汇总目录 |
| `target/` | Rust 构建产物 |
| `resources/gen/` | 构建信息等生成物 |
| `docs/changes/`、`docs/diff/` | 提交信息与 diff 导出的中间产物 |
| `.venv/`、`node_modules/` | 本地依赖目录 |
| `.idea/`、`.vscode/` 等编辑器目录 | 本地 IDE 配置 |

以下内容无论位于何处均不得提交：

- 真实 Cookie、TGC、JSESSIONID、accessToken、访问令牌或签名私钥；
- 学号、姓名、身份证号、手机号、银行卡号、宿舍房间号等个人信息；
- 未脱敏的抓包响应、日志或测试夹具；
- 真实账号的 `config.json`、`credentials.json`。

测试响应应经脱敏后放入 `resources/tests/`，且不得包含可识别个人身份的信息。

---

## 十二、命令速查

| 场景 | 命令 |
|:-----|:-----|
| 克隆（默认检出 `develop`） | `git clone git@github.com:bytecascade-Lee/hust-cli.git` |
| 初始化开发环境 | `just setup`（等价：`uv run ./scripts/setup.py`） |
| 检查开发环境 | `just doctor`（只读） |
| 同步 `develop` | `git pull --ff-only github develop` |
| 从 `develop` 建分支 | `git checkout -b feat/xxx develop` |
| 未推送分支同步 `develop` | `git rebase github/develop` |
| 已推送分支同步 `develop` | `git merge github/develop` |
| 合并功能到 `develop` | `git merge --no-ff feat/xxx -m "Merge branch 'feat/xxx' into develop"` |
| 预览下一个版本号 | `just bump patch --dry-run` |
| 创建发布 tag | `just bump patch`（在 `master` 上，只创建不推送） |
| 推送 tag 触发发布 | `git push github vX.Y.Z` |
| 删除远程分支 | `git push github --delete <branch>` |
| 查看提交计数 | `git rev-list --count HEAD` |
| 查看拓扑 | `git log --oneline --graph --all` |
