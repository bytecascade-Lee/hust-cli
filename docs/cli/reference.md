<!-- 本文件由 `just code` 自动生成，请勿手动编辑。 -->

**Contents:**

- [`hust`](#hust)
  - [`hust auth`](#hust-auth)
    - [`hust auth login`](#hust-auth-login)
    - [`hust auth qr`](#hust-auth-qr)
    - [`hust auth status`](#hust-auth-status)
    - [`hust auth logout`](#hust-auth-logout)
  - [`hust balance`](#hust-balance)
    - [`hust balance card`](#hust-balance-card)
    - [`hust balance net`](#hust-balance-net)
    - [`hust balance electricity`](#hust-balance-electricity)
      - [`hust balance electricity config`](#hust-balance-electricity-config)
      - [`hust balance electricity list`](#hust-balance-electricity-list)
  - [`hust bill`](#hust-bill)
  - [`hust exam`](#hust-exam)
    - [`hust exam semesters`](#hust-exam-semesters)
  - [`hust free-room`](#hust-free-room)
    - [`hust free-room buildings`](#hust-free-room-buildings)
  - [`hust schedule`](#hust-schedule)
    - [`hust schedule today`](#hust-schedule-today)
    - [`hust schedule week`](#hust-schedule-week)
    - [`hust schedule semester`](#hust-schedule-semester)
  - [`hust grade`](#hust-grade)
    - [`hust grade semester`](#hust-grade-semester)
    - [`hust grade year`](#hust-grade-year)
    - [`hust grade all`](#hust-grade-all)
  - [`hust homework`](#hust-homework)
  - [`hust course`](#hust-course)
    - [`hust course search`](#hust-course-search)
    - [`hust course outline`](#hust-course-outline)
  - [`hust seat`](#hust-seat)
    - [`hust seat campuses`](#hust-seat-campuses)
  - [`hust sport`](#hust-sport)
    - [`hust sport semesters`](#hust-sport-semesters)
  - [`hust phone`](#hust-phone)
  - [`hust register`](#hust-register)
  - [`hust library`](#hust-library)
    - [`hust library current`](#hust-library-current)
    - [`hust library history`](#hust-library-history)
  - [`hust lost`](#hust-lost)
    - [`hust lost missing`](#hust-lost-missing)
    - [`hust lost found`](#hust-lost-found)
    - [`hust lost mine`](#hust-lost-mine)
  - [`hust volunteer`](#hust-volunteer)
    - [`hust volunteer grade`](#hust-volunteer-grade)
  - [`hust homepage`](#hust-homepage)
  - [`hust info`](#hust-info)

# hust 命令参考

HUST 校园服务命令行工具

**Usage:** `hust [OPTIONS] <COMMAND>`

## Options

- **`--json`**

  输出机器可读的 JSON

- **`--no-color`**

  禁用彩色输出

- **`-v`, `--verbose`**

  提高日志详细程度：-v 调试，-vv 追踪，-vvv 同时输出到终端

- **`--dump-dir <DIR>`**

  把原始 HTTP 响应落盘到指定目录，便于采集协议夹具

## `hust auth`

身份验证和会话管理

**Usage:** `hust auth <COMMAND>`

### `hust auth login`

扫描二维码登录 HUSTPass CAS

**Usage:** `hust auth login [OPTIONS]`

#### Options

- **`--qr-format <QR_FORMAT>`**

  二维码渲染格式

  Default value: `auto`

  Possible values:

  - `auto`: 检测到终端图像协议时使用图像，否则回退 Unicode 半块
  - `unicode`: 强制黑白对比的 Unicode 半块渲染
  - `image`: 使用检测到的终端图像协议，不支持时返回错误
  - `sixel`: Sixel 图形（Windows Terminal、foot、mintty 等）
  - `iterm2`: iTerm2 内联图像协议（iTerm2、WezTerm 等）
  - `kitty`: Kitty 图形协议（kitty、Ghostty 等）

### `hust auth qr`

两步二维码登录：创建二维码图像或等待现有 UUID

**Usage:** `hust auth qr [OPTIONS]`

#### Options

- **`--save`**

  步骤 1：创建二维码图片并退出

- **`--out <FILE>`**

  将二维码图片写入指定文件（等价于同时启用 --save）

- **`--uuid <UUID>`**

  步骤 2：等待扫描现有二维码 UUID

### `hust auth status`

检查已保存的 CAS 会话

**Usage:** `hust auth status`

### `hust auth logout`

删除已保存的 CAS 会话

**Usage:** `hust auth logout`

## `hust balance`

查询校园卡与网费余额（不指定子命令时查询全部）

**Usage:** `hust balance [COMMAND]`

### `hust balance card`

仅查询校园卡余额

**Usage:** `hust balance card`

### `hust balance net`

仅查询网费余额

**Usage:** `hust balance net`

### `hust balance electricity`

查询电费或管理电费房间配置

**Usage:** `hust balance electricity [COMMAND]`

#### `hust balance electricity config`

配置电费房间（缺少参数时在 TTY 中交互补全；非 TTY 或 --json 返回交互不可用错误）

**Usage:** `hust balance electricity config [OPTIONS]`

##### Options

- **`--area <ID>`**

  区域 ID；不填则在终端中交互选择

- **`--building <ID>`**

  楼栋 ID；不填则在终端中交互选择

- **`--floor <N>`**

  楼层；不填则在终端中交互选择

- **`--room <ID>`**

  房间 ID；不填则在终端中交互选择

#### `hust balance electricity list`

列出可选区域、楼栋、楼层或房间

**Usage:** `hust balance electricity list [OPTIONS]`

##### Options

- **`--area <ID>`**

  区域 ID；不填则列出所有区域

- **`--building <ID>`**

  楼栋 ID；必须同时提供 --area

- **`--floor <N>`**

  楼层；填写后列出该层房间，必须同时提供 --area 和 --building

## `hust bill`

查询校园卡消费与充值账单

**Usage:** `hust bill [OPTIONS]`

### Options

- **`--page <PAGE>`**

  页码，从 1 开始

  Default value: `1`

- **`--size <SIZE>`**

  每页条数，最多 1000

  Default value: `20`

- **`--full`**

  显示更多字段（支付方式、消费方式、地点、备注、订单号）

## `hust exam`

查询考试安排（默认查询当前学期）

**Usage:** `hust exam [OPTIONS]
       exam <COMMAND>`

### Options

- **`--semester <SEMESTER>`**

  学期代码，缺省使用当前学期

- **`--course <NAME>`**

  按课程名称过滤

- **`--type <EXAM_TYPE>`**

  考试类型

  Default value: `normal`

  Possible values:

  - `normal`: 正常考试
  - `makeup`: 补考/缓考

### `hust exam semesters`

列出可用学期

**Usage:** `hust exam semesters`

## `hust free-room`

查询空闲教室（必须指定 --building，或使用 buildings 子命令）

**Usage:** `hust free-room [OPTIONS]
       free-room <COMMAND>`

### Options

- **`--building <CODE>`**

  楼栋编号（查询空闲教室时必填，可通过 `free-room buildings` 查询）

- **`--date <DATE>`**

  查询日期（YYYY-MM-DD，缺省今天）

- **`--start <PERIOD>`**

  起始节次（1~11，缺省 1）

- **`--end <PERIOD>`**

  结束节次（2~12，缺省 12）

### `hust free-room buildings`

列出可查询的楼栋

**Usage:** `hust free-room buildings`

## `hust schedule`

查询课程表（不指定子命令时查询今天）

**Usage:** `hust schedule [COMMAND]`

### `hust schedule today`

查询指定日期的课表（不指定子命令时的默认行为）

**Usage:** `hust schedule today [OPTIONS]`

#### Options

- **`--date <DATE>`**

  查询日期（YYYY-MM-DD，缺省今天）

### `hust schedule week`

查询按周课表

**Usage:** `hust schedule week [OPTIONS]`

#### Options

- **`--semester <SEMESTER>`**

  学期代码，缺省使用当前学期

- **`--week <WEEK>`**

  周次（缺省当前周）

### `hust schedule semester`

查询整学期课表

**Usage:** `hust schedule semester [OPTIONS]`

#### Options

- **`--semester <SEMESTER>`**

  学期代码，缺省使用当前学期

## `hust grade`

查询成绩

**Usage:** `hust grade <COMMAND>`

### `hust grade semester`

查询单学期成绩

**Usage:** `hust grade semester [OPTIONS]`

#### Options

- **`--year <YEAR>`**

  学年起始年份（例如 2001，范围 1900~2100），缺省为当前学年

- **`--semester <SEMESTER>`**

  学期（1 或 2），缺省为当前学期

  Possible values: `1`, `2`

### `hust grade year`

查询整个学年成绩

**Usage:** `hust grade year [OPTIONS]`

#### Options

- **`--year <YEAR>`**

  学年起始年份（例如 2001，范围 1900~2100），缺省为当前学年

### `hust grade all`

查询全部成绩

**Usage:** `hust grade all [OPTIONS]`

#### Options

- **`--gpa`**

  逐学期查询课程明细，以精确计算总绩点

## `hust homework`

查询智慧课程平台作业列表

**Usage:** `hust homework [OPTIONS]`

### Options

- **`--page <PAGE>`**

  只查询指定页；缺省查询全部页

## `hust course`

查询智慧课程平台课程（不指定子命令时查询我学的课）

**Usage:** `hust course [OPTIONS]
       course <COMMAND>`

### Options

- **`--semester <SEMESTER>`**

  学期代码（例如 20011），缺省使用当前学期

- **`--progress`**

  同时查询每门课程的学习进度（每门课额外请求一次）

### `hust course search`

按课程名称关键字查询全校课程

**Usage:** `hust course search <KEYWORD>`

#### Arguments

- **`<KEYWORD>`**

  课程名称关键字（例如 C++）

### `hust course outline`

查询课程章节目录与任务点

**Usage:** `hust course outline [OPTIONS] <INDEX>`

#### Arguments

- **`<INDEX>`**

  课程序号（`hust course` 列表中的序号，从 1 开始）

#### Options

- **`--semester <SEMESTER>`**

  学期代码（例如 20011），缺省使用当前学期

- **`--tasks`**

  抓取章节目录下所有任务点（视频、文档、测验等）；请求量较大，默认不启用

- **`--concurrency <N>`**

  抓取任务点时的并发数（需与 --tasks 一起使用）

  Default value: `4`

## `hust seat`

查询自习座位占用情况（不指定子命令时查询主校区教学楼）

**Usage:** `hust seat [OPTIONS]
       seat <COMMAND>`

### Options

- **`--campus <CAMPUS>`**

  校区名称（缺省主校区；主校区不存在时使用第一个校区，可通过 `hust seat campuses` 查询）

- **`--building <BUILDING>`**

  教学楼名称（运行 `hust seat` 查看可查询楼栋）

### `hust seat campuses`

列出可查询的校区

**Usage:** `hust seat campuses`

## `hust sport`

查询学校体育体测成绩（默认查询当前学期）

**Usage:** `hust sport [OPTIONS]
       sport <COMMAND>`

### Options

- **`--semester <SEMESTER>`**

  体测学期编号（可通过 `sport semesters` 查询），缺省使用当前学期

### `hust sport semesters`

列出可选体测学期

**Usage:** `hust sport semesters`

## `hust phone`

查询全校电话

**Usage:** `hust phone [OPTIONS]`

### Options

- **`--keyword <KEYWORD>`**

  单位名称或电话号码关键字，缺省返回全部电话

## `hust register`

查询学期注册信息

**Usage:** `hust register`

## `hust library`

查询图书馆当前借阅与历史借阅（不指定子命令时查询当前借阅）

**Usage:** `hust library [COMMAND]`

### `hust library current`

查询当前借阅

**Usage:** `hust library current`

### `hust library history`

查询历史借阅

**Usage:** `hust library history [OPTIONS]`

#### Options

- **`--page <PAGE>`**

  页码，从 1 开始

  Default value: `1`

## `hust lost`

查询失物招领信息（不指定子命令时查询丢失启事）

**Usage:** `hust lost [OPTIONS] [COMMAND]`

### Options

- **`--keyword <KEYWORD>`**

  物品名称或描述关键字（对 mine 同样生效）

- **`--page <PAGE>`**

  页码，从 1 开始（对 mine 同样生效）

  Default value: `1`

- **`--size <SIZE>`**

  每页条数（对 mine 同样生效）

  Default value: `12`

- **`--status <STATUS>`**

  查询状态，仅丢失/招领查询生效；缺省为寻找中/招领中

  Possible values:

  - `active`: 寻找中 / 招领中
  - `closed`: 已找到 / 已领走

### `hust lost missing`

查询丢失启事（默认）

**Usage:** `hust lost missing`

### `hust lost found`

查询招领启事

**Usage:** `hust lost found`

### `hust lost mine`

查询我发布的失物招领

**Usage:** `hust lost mine`

## `hust volunteer`

查询第二课堂成绩单与志愿时长

**Usage:** `hust volunteer <COMMAND>`

### `hust volunteer grade`

查询第二课堂成绩单

**Usage:** `hust volunteer grade`

## `hust homepage`

在默认浏览器中打开主页

**Usage:** `hust homepage [OPTIONS]`

### Options

- **`--repo <REPO>`**

  指定仓库

  Default value: `github`

  Possible values:

  - `github`: GitHub 仓库
  - `cnb`: CNB 仓库

## `hust info`

显示版本与构建信息

**Usage:** `hust info`
