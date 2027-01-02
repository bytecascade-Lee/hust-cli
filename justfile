set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]

# 变量
uv := "uv"
scripts_dir := "scripts"
site_dir := "web/site"

# 列出所有可用命令
default:
    @just --list

# 环境

# 初始化开发环境
setup:
    {{ uv }} run python {{ scripts_dir }}/setup.py

# 检查开发环境，不修改任何东西
doctor:
    {{ uv }} run python {{ scripts_dir }}/setup.py --check

# 开发

# 启动开发环境，用法: just dev x86_64-pc-windows-msvc [参数]
dev target *args:
    {{ uv }} run python {{ scripts_dir }}/dev.py -t {{ target }} {{ args }}

# 构建

# 本地构建，用法: just build 0.1.0 x86_64-pc-windows-msvc
build ver target:
    {{ uv }} run python {{ scripts_dir }}/build.py -v {{ ver }} -t {{ target }} -m local

# 本地发布，需先 build 同一版本
release ver:
    {{ uv }} run python {{ scripts_dir }}/release.py -v {{ ver }} -m local

# 测试

# 运行 Rust 测试，用法: just test x86_64-pc-windows-msvc
test target:
    {{ uv }} run python {{ scripts_dir }}/test.py -t {{ target }} -m local

# 检查 & 修复

# 运行所有只读检查，用法: just lint x86_64-pc-windows-msvc
lint target:
    {{ uv }} run python {{ scripts_dir }}/lint.py -t {{ target }}

# 格式化 Rust 与脚本代码
format:
    {{ uv }} run python {{ scripts_dir }}/format.py

# 应用安全自动修复，用法: just fix x86_64-pc-windows-msvc
fix target:
    {{ uv }} run python {{ scripts_dir }}/fix.py -t {{ target }}

# 脚本工具

# 打发布 tag，用法: just bump patch / just bump prerelease --serial
bump *args:
    {{ uv }} run python {{ scripts_dir }}/bump.py {{ args }}

# 生成代码
code:
    {{ uv }} run python {{ scripts_dir }}/codegen.py

# 生成提交信息
msg *args:
    {{ uv }} run python {{ scripts_dir }}/tool/generate_commit_message.py {{ args }}

# 导出 git 变更到 docs/diff
diff *args:
    {{ uv }} run python {{ scripts_dir }}/tool/export_git_diff.py {{ args }}

# Web 站点

# Web 站点操作，用法: just site dev / build / preview / check / install
site *args:
    {{ uv }} run python {{ scripts_dir }}/site.py {{ args }}

# 清理

# 清理 Rust 构建产物
clean:
    cargo clean --manifest-path app/Cargo.toml
