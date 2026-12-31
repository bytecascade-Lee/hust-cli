# HUST CLI 使用说明

`hust` 是华中科技大学校园服务命令行工具。完整命令与参数说明见 [reference.md](reference.md)。

## 安装

发布包为便携 zip，解压后把 `hust`（Windows 上为 `hust.exe`）放到 `PATH` 中即可使用：

```sh
hust --help
hust info
```

## 登录

首次使用需要登录 HUSTPass CAS：

```sh
hust auth login
hust auth status
```

不再使用时可通过 `hust auth logout` 删除本地会话。

## 常用命令

```sh
# 校园卡与网费
hust balance

# 课表与考试
hust schedule today
hust schedule week
hust exam list

# 成绩与作业
hust grade all
hust homework

# 课程查询
hust course
hust course --progress
hust course search C++
hust course outline 1
hust course outline 1 --tasks --concurrency 4

# 第二课堂成绩单
hust volunteer grade

# 其他
hust library current
hust bill
hust lost
hust seat
hust sport
hust phone
hust register
hust free-room --building 0101
```

全局选项：

- `--json`：输出机器可读的 JSON
- `--no-color`：禁用彩色输出
- `-v` / `-vv` / `-vvv`：提高日志详细程度
- `--dump-dir <DIR>`：把原始 HTTP 响应落盘，便于排查协议问题

## Shell 补全

发布包的 `completions/` 目录包含以下补全脚本：

- `hust.bash`：在 Bash 中 `source completions/hust.bash`
- `_hust`：加入 Zsh 的 `fpath` 后执行 `compinit`
- `hust.fish`：放到 `~/.config/fish/completions/hust.fish`
- `_hust.ps1`：在 PowerShell 配置文件中 dot-source

例如 Zsh：

```sh
fpath=(/path/to/completions $fpath)
autoload -Uz compinit
compinit
```

## Man Pages

发布包的 `man/` 目录包含 `hust.1` 以及各子命令的 man page。Unix / macOS 下可复制到 man 目录：

```sh
cp man/*.1 "$HOME/.local/share/man/man1/"
man hust
```

## 许可证

本项目许可证见发布包根目录的 `LICENSE-MIT`、`LICENSE-APACHE-2.0`，第三方组件声明见 `THIRD_PARTY_NOTICES.md`。
