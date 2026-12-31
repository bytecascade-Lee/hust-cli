# 校园协议说明

> 本文档是 `hust-cli` 的协议架构说明，记录认证、子系统会话、端点、响应格式与调试观测约定。
> 所有字段以当前实现代码为准；学校接口改版时需同步更新本文档与测试夹具。

## 1. 通用约束

- **响应格式混杂**：同一域名下可能同时存在 JSON、HTML 页面片段、XML/SOAP 与登录页。解析前必须先按状态码、Content-Type 与正文特征判别类型，禁止假设响应一定是 JSON。
- **登录页检测**：多数接口在会话失效时返回 `200` 的 HTML 登录页或跳转脚本，需要识别后重登一次；重试仍失败返回 `auth_required`。
- **会话存储**：凭据文件 `config/credentials.json`，键为 `session:cas`，内容为 `CasSession { version, saved_at, cookies, user_info }`。
- **日志脱敏**：HTTP 日志只记录 `origin + path`，不把查询参数中的票据写入日志。
- **Cookie**：请求按域名、路径、Secure 与过期时间匹配；CAS Cookie 不复制到业务子域，每个子系统单独换票。

## 2. HUSTPass CAS（`pass.hust.edu.cn`）

### 2.1 扫码登录

1. 生成随机 UUID，二维码内容为：

   ```text
   https://pass.hust.edu.cn/cas/qyQrLogin?uuid=<32位无连字符hex>&service=
   ```

2. 轮询扫码状态：

   ```http
   GET https://pass.hust.edu.cn/cas/checkQRCodeScan?random=<随机值>&uuid=<uuid>
   X-Requested-With: XMLHttpRequest
   Accept: application/json, text/javascript, */*; q=0.01
   Referer: https://pass.hust.edu.cn/cas/login
   ```

   - 空响应（或纯空白）表示尚未扫码；
   - JSON `{"redirect_url":"..."}` 表示扫码完成；
   - 非空且非 JSON 响应视为上游错误。
   - 轮询间隔 3 秒，最多 60 次。

3. 跟随 `redirect_url`，允许重定向并逐跳保存 `Set-Cookie`；随后请求 `GET /cas/login` 校验：
   - 3xx 且 `Location` 包含 `one.hust.edu.cn` ⇒ 已登录；
   - 否则会话无效。

4. 通过 one.hust OAuth2 获取 `accessToken` 并调用 `getMyInfo` 缓存用户信息；失败只记录警告，不阻断登录。

### 2.2 二维码图片与两段式

- `hust auth login` 在终端渲染二维码并轮询；要求 stderr 为终端，否则提示改用两段式。
- `hust auth qr --save [--out PATH]` 生成 PNG 并输出 UUID、图片路径、过期时间与下一步命令。
- `hust auth qr --uuid <UUID>` 单独等待扫码。
- 二维码默认路径：`<temp_dir>/hust-qr-<uuid前8位>.png`。

## 3. mhub（`mhub.hust.edu.cn`）

### 3.1 会话

```http
GET https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fmhub.hust.edu.cn%2Fcas%2Flogin%3FredirectUrl%3D%2FksapController%2FurlUserKs
```

跟随重定向后保存 `JSESSIONID`（域 `mhub.hust.edu.cn`）。业务请求自动附 Cookie 与 `Referer: https://mhub.hust.edu.cn/ksapController/urlUserKs`；遇到登录 HTML 自动重登一次。

### 3.2 接口

| 功能 | 请求 | 响应 |
|---|---|---|
| 当前学期 | `GET /CommonController/xqOpthions` | JSON `{ xqOptions: { XQH, XQMC, QSRQ, JSRQ, ... } }` |
| 学期列表 | `GET /CommonController/getXqList` | JSON 数组 `[{ XQH, XQMC, QSRQ, JSRQ, JDXQMC }]` |
| 考试查询 | `POST /ksapController/getStuKsxx` | JSON `{ list: [...] }` |
| 学期成绩 | `GET /CjcxController/fianCjInfo?xn=<学年>&xq=<1|2>` | **HTML 表格** |
| 历年成绩 | `GET /CjcxController/lncjcx` | **HTML 表格** |
| 全校课程查询 | `GET /wyckController/queryCourseList?kcmc=<关键字>` | JSON 数组 `[{ KCMC, KCBH, KTMC, tr: [...] }]` |

考试请求体字段（小写）：

```json
{
  "pageIndex": 1,
  "pageSize": 100,
  "kslx": "1",
  "kcmc": "",
  "xqh": "20252"
}
```

- `kslx=1` 正常考试，`kslx=0` 补考/缓考。
- 考试记录字段：`KCMC` 课程、`KSRQ` 日期（如 `2001-05-30 AM`）、`JSMC` 地点、`KSLX` 类型、`DWMC` 院系、`XQH` 学期、`XM` 姓名、`SFID` 学号等。
- 全校课程查询参数 `kcmc` 为课程名称关键字（如 `C++`）；每条记录对应一个课堂，`KCMC` 课程名称、`KCBH` 课程编号、`KTMC` 课堂名称，`tr` 数组为上课安排：`XM` 教师、`XQ` 星期、`JSMC` 教室、`QSJC`/`JSJC` 起止节次、`QSZC`/`JSZC` 起止周次。

### 3.3 成绩 HTML 解析

- 使用 `scraper` 按表头列名定位，不按位置或 `<td>` 字面量切分。
- 学期页字段：`课程名称`、`学分`、`成绩`、`备注`；汇总行包括 `加权排名成绩`、`必修课总学分`、`公选课总学分`、`总学分`。
- 历年页按 `学年`、`学期`、`学期加权`、`必修学分`、`学年加权` 解析，含 `rowspan` 行合并。
- 绩点公式：`score >= 95 → 5.0`；`60 <= score < 95 → 1.5 + (score - 60) * 0.1`；`< 60 → 0`；按学分加权并保留 2 位小数。
- 当前学期推算：9–12 月为当年第一学期，2–8 月为上一学年第二学期，1 月为上一学年第一学期；优先使用服务端 `xqOpthions`。

## 4. hubs（`hubs.hust.edu.cn`）

### 4.1 会话

```http
GET https://hubs.hust.edu.cn/cas/login
```

跟随重定向，保存 `JSESSIONID` 与 `XSRF-TOKEN`。业务请求需同时携带 Cookie 与请求头 `x-xsrf-token: <XSRF-TOKEN>`，并设置 `Referer: https://hubs.hust.edu.cn/basicInformation/scheduleInformation/index`。登录 HTML 检测后自动重登一次。

### 4.2 课表接口

| 功能 | 请求 | 说明 |
|---|---|---|
| 当前学期 | `GET /schedule/getCurrentXq` | JSON `{ XQH, XQMC, QSRQ, JSRQ, QMKSZC }` |
| 当前周信息 | `GET /schedule/selectZzc?dateTime=YYYY-MM-DD` | JSON 含 `DQZC`、`ZZC`、`ZCFW`、`DQXQ`、`SFFJ` |
| 单日课表 | `GET /schedule/getStudentScheduleByDate?DATE=YYYY-MM-DD` | JSON 数组，字段 `KCMC`、`JC`、`JSMC`、`JGXM`、`QZZC`、`SKXS`、`XQ` |
| 周课表 | `GET /schedule/getStudentScheduleByzc?XQH=<学期>&ZC=<周>` | 同上课程数组 |
| 学期课表 | `GET /schedule/getStudentScheduleByXqh?XQH=<学期>` | 数组，每项含 `ZC`、`KS`、`JS` 与 `MONDAY`…`SUNDAY` |

`XQ` 兼容数字与英文星期名（`1`/`MONDAY` 等）；`ZC` 等数字字段兼容字符串、数字与 null。

## 5. one.hust（`one.hust.edu.cn`）

### 5.1 OAuth2 与 accessToken

```text
GET https://pass.hust.edu.cn/cas/login?service=https://pass.hust.edu.cn/cas/oauth2.0/authorize?client_id=nup&response_type=code&redirect_uri=https://one.hust.edu.cn/cas.html?service=https://one.hust.edu.cn/&scope=all
  → 3xx 链路（最多 5 跳）→ Location 中带 code
GET https://one.hust.edu.cn/apim/sems-authc/oauth2/casToken/<code>/nup
  → {"code":200,"msg":"操作成功","data":{"accessToken":"..."}}
```

- 该流程手动跟随且不自动跟随重定向，以捕获 `code`；成功后把 `accessToken` 写入 Cookie（域 one、路径 `/`），同时作为 `Authorization: Bearer <token>`。
- token 响应非 JSON、`code != 200` 或缺少 `data.accessToken` 都归为 `upstream`。

### 5.2 用户信息

```http
POST https://one.hust.edu.cn/apim/sems-tp-nup/infoData/getMyInfo
Content-Type: application/json;charset=UTF-8
X-Requested-With: XMLHttpRequest
Referer: https://one.hust.edu.cn/
Authorization: Bearer <accessToken>

{}
```

响应 `data` 中映射：`USER_NAME` 姓名、`ID_NUMBER` 学工号、`ID_TYPE_NAME` 身份、`UNIT_NAME` 院系、`USER_SEX` 性别、`EMAIL` 邮箱、`MOBILE` 手机。

### 5.3 场景与余额

余额接口要求额外请求头 `sceneId`，值来自首页场景接口：

```http
POST https://one.hust.edu.cn/apim/sems-tp-nup/homePage/sceneData
Authorization: Bearer <accessToken>
Content-Type: application/json;charset=UTF-8
X-Requested-With: XMLHttpRequest
Referer: https://one.hust.edu.cn/

{}
→ data.SCENE.TEMPLATE[0].TEMPLATE_ID
```

随后查询余额：

```http
POST https://one.hust.edu.cn/apim/sems-tp-nup/card/balance/getHustPersonBalance
Authorization: Bearer <accessToken>
sceneId: <TEMPLATE_ID>
Content-Type: application/json;charset=UTF-8
X-Requested-With: XMLHttpRequest
Referer: https://one.hust.edu.cn/

{}
→ data.SCHOOL_CARD / data.INTERNET_FEES
```

- 状态码 401/403、正文以 `<` 开头、业务 `code` 为 401/403 均视为认证失效。
- 认证失效时用 CAS OAuth2 自动刷新 `accessToken` 并重试一次；成功后更新会话 Cookie。

## 6. sdhq 电费 WebService（`http://sdhq.hust.edu.cn`）

### 6.1 会话与请求头

- CAS 入口：`https://pass.hust.edu.cn/cas/login?service=http://sdhq.hust.edu.cn/MobileUtilityPay/cas/neusoftcas.aspx`。
- 使用企业微信移动端 UA（`MOBILE_USER_AGENT`），先请求 CAS，再跟随一次到 sdhq 登录页，保存 `ASP.NET_SessionId`。
- 每个电费接口请求携带签名头：

  ```text
  payload = {"um":"phAPI","pw":"phAPI","tm":<unix秒>}
  X-AuthToken = 小写 hex(SM2_encrypt(固定 SEC1 公钥, payload))
  X-Timestamp = <unix秒>
  X-Signature = 小写 hex(SM3(X-AuthToken + X-Timestamp + SIGN_SALT))
  User-Agent: <企业微信移动端 UA>
  Referer: http://sdhq.hust.edu.cn/MobileUtilityPay/hust/
  Accept: application/json, text/plain, */*
  ```

- 响应为 XML；`resultInfo.result == 1` 表示成功，否则提取 `msg` 返回 `upstream` 错误。
- 401/403、3xx 或正文以 `<!doctype` / `<html` 开头视为登录失效，重登一次。

### 6.2 端点

| 功能 | 请求 | 关键响应 |
|---|---|---|
| 区域 | `GET /MobileUtilityPay/PurchaseWebService.asmx/getAreaInfo?areaType=0` | `areaInfoList.areaInfo[]`：`AreaID`、`AreaName` |
| 楼栋 | `GET .../getArchitectureInfo?Area_ID=<区域ID>` | `architectureInfoList.architectureInfo[]`：`ArchitectureID`、`ArchitectureName`、`ArchitectureStorys` |
| 房间 | `GET .../getRoomInfo?Architecture_ID=<楼栋ID>&Floor=<楼层>` | `roomInfoList.RoomInfo[]`：`RoomNo`、`RoomName` |
| 电表 | `GET .../getRoomMeterInfo?Room_ID=<房间ID>` | `roomInfo.RoomAddr`、`meterList.MeterInfo[].meterId` |
| 电量余额 | `GET .../getReserveHKAM?AmMeter_ID=<电表ID>` | `remainPower`、`unit`、`state`、`readTime`、`meterPrice.basePrice` |

配置保存在 `config/config.json` 的 `balance.electricity`，完整保存区域/楼栋/楼层/房间/地址/电表快照；必须配置后才能查询电费。

## 7. smartcourse（`smartcourse.hust.edu.cn`）

### 7.1 会话获取

- 作业列表接口位于智慧课程平台（超星），不直接接受 CAS Cookie，需要先通过 CAS 子系统登录换取 smartcourse 会话。
- CAS 入口：

  ```text
  GET https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fsmartcourse.hust.edu.cn%2Ffyportal-smartcourse%2Fsso%2Fhust
  ```

- 使用已保存的 CAS 会话（`CASTGC`）跟随重定向链，登录成功后保存 `smartcourse.hust.edu.cn` 域下 Cookie；会话 Cookie 以 `fanyamoocs`（或 `fanyaportal_jsessionid`）为标识。登录落地页是平台首页，作业列表需要再单独请求。
- 作业请求返回 3xx、401/403，或页面出现 `passport-smartcourse/login` / 统一身份认证页时视为会话失效：清除旧 smartcourse 会话 Cookie 后重新 CAS 登录，并重试一次。

### 7.2 作业列表

```http
GET https://smartcourse.hust.edu.cn/mooc-smartcourse/mooc-ans/mooc2/work/all-task?pageNum=<页码>
```

- 返回服务端渲染 HTML，没有 JSON 接口。
- 每条作业位于 `div.bottomList li[data]`：
  - `data`：作业详情页 URL；
  - `p.overHidden2`：作业标题；
  - `span.courseName`：所属课程；
  - `span.stuStatus`：学生状态（未提交、已完成、待批阅等）；
  - `div.time`：剩余时间提示（可能不存在）。
- 分页信息位于页面脚本：`nowPage` 与 `pageNum`，分别表示当前页和总页数；`--page` 只查询指定页，缺省遍历全部页。

### 7.3 我学的课

课程列表同样使用服务端渲染 HTML：

1. 先请求课程页面：

   ```http
   GET https://smartcourse.hust.edu.cn/fyportal-smartcourse/wfw/courselist/course3
   ```

   - 页面 `#stukc` 区域包含学期下拉框 `ul.selectEn_con[name="xq"] li`，每个选项的 `value` 是平台内部 `sectionId`，`semesternum` 是学期代码（如 `20261`）。
   - `.spaceBox` 的 `sectionid` 与 `semesternum` 属性表示页面当前选中的学期；`selectEn_name` 提供当前学期名称。
2. 再请求课程列表 HTML 片段：

   ```http
   GET https://smartcourse.hust.edu.cn/fyportal-smartcourse/fyportal/wfw/courselist/getStudyCourse
     ?searchKcxzid=&moreplat=0&sectionId=<sectionId>&semesterNum=<semesterNum>
     &coursesource=0&coursename=&searchkkstatus=0&belongSchoolId=0&labelid=0
     X-Requested-With: XMLHttpRequest
     Referer: https://smartcourse.hust.edu.cn/fyportal-smartcourse/wfw/courselist/course3
   ```

   - `sectionId` 与 `semesterNum` 必须成对匹配；`sectionId=0` 且 `semesterNum` 为空表示全部学期。
   - 返回 HTML 片段，每条课程为 `li.w_couritem`：`cname` 属性或 `h3` 为课程名，`dd.myxueke_dd` 中 `学分：` 与 `课时：` 分别为学分和课时。
   - 每条课程还带课程标识属性：`cid`（课程 ID）、`classid`（教学班 ID）、`personId`/`personid`（cpi）、`kcenc`（课程访问口令）；查询章节目录与进度时需要这些字段。
   - 会话失效时返回 302（跳转 `/mh-smartcourse/?loginType=4...`）或登录页 HTML，需清除旧 smartcourse 会话 Cookie 后重新 CAS 登录并重试一次。

### 7.4 学习进度

```http
GET https://smartcourse.hust.edu.cn/fyportal-smartcourse/fyportal/wfw/courselist/getstudyprogress
  ?personId=<cpi>&classId=<classid>&courseId=<cid>&ckenc=<kcenc>
X-Requested-With: XMLHttpRequest
Referer: https://smartcourse.hust.edu.cn/fyportal-smartcourse/wfw/courselist/course3
```

- 请求参数 `ckenc` 取自课程列表 `li.w_couritem` 的 `kcenc` 属性（属性 `ckenc` 不用于此接口）。
- 返回 JSON：`{"status":true,"jobcount":8,"finishjobcount":6,"rwdscore":75}`。`rwdscore` 为学习进度百分比（0–100），`jobcount` 为任务点总数，`finishjobcount` 为已完成任务点数；`status` 为 `false` 视为失败。
- 每门课程一次请求，页面列表本身不含这三项；2026-12-31 实测。
- 只读命令 `hust course --progress` 默认不开启，开启后并发 4 查询。

### 7.5 章节目录与任务点

章节目录树：

```http
GET https://smartcourse.hust.edu.cn/mooc-ans/mycourse/studentstudycourselist
  ?courseId=<cid>&chapterId=0&clazzid=<classid>&cpi=<cpi>&mooc2=1
```

- 返回 HTML 片段；外层为 `ul > li`，每个节点是 `div.posCatalog_select`：
  - 章 / 节节点：`id="<数字>"`，标题取 `span.posCatalog_title` 的 `title` 属性或文本，编号取 `em.posCatalog_sbar`；
  - 知识点叶子节点：`id="cur<knowledgeId>"`，标题取 `span.posCatalog_name`，去掉 `cur` 前缀即 `knowledgeid`；
  - 子节点在兄弟元素 `div.posCatalog_level > ul > li` 中递归。
- 叶子节点的未完成任务点数取 `input.jobUnfinishCount` 的 `value`；缺失时取 `span.orangeNew` 的文本（实测 `0` 表示已完成）；二者都没有时不推断完成状态。
- 课程暂无线上内容时返回空 `ul`（不视为错误）；2026-12-31 实测。

知识点卡片列表：

```http
GET https://smartcourse.hust.edu.cn/mooc-ans/mycourse/studentstudyAjax
  ?courseId=<cid>&clazzid=<classid>&chapterId=<knowledgeid>&cpi=<cpi>
  &verificationcode=&mooc2=1&toComputer=false&microTopicId=0&editorPreview=0
  &isPreviewVideo=false&videoWidth=0&videoHeight=0&targetVideoJobId=&cardIndex=0&ut=s
```

- 卡片数量取 `input#cardcount` 的 `value`；无该字段时按 `ul.prev_ul li` 数量，仍无则按 1。
- 随后对每张卡片（`num` 从 0 开始）请求：

```http
GET https://smartcourse.hust.edu.cn/mooc-ans/knowledge/cards
  ?clazzid=<classid>&courseid=<cid>&knowledgeid=<knowledgeid>&num=<卡片序号>&ut=s
  &cpi=<cpi>&v=2025-0424-1038-4&mooc2=1&isMicroCourse=false&editorPreview=0&crossId=
```

- 页面中先出现 `mArg = "";`，再出现 `mArg = {...};`；解析时取最后一个后跟 `{` 的 `mArg` 赋值，按括号配平（跳过字符串内的括号）截取 JSON。
- `attachments[]` 为主要数据：`type`（`video`、`document`、`workid` 等）、`jobid`、`objectId`/`objectid`、`isPassed`、`attDuration`（秒）、`playTime`（毫秒），以及 `property.{module,name,title,workid,size,objectid}`。视频 `module=insertvideo`、文档 `module=insertdoc`、测验为 `workid`/`work`。
- 并发请求时偶发缺少 `mArg`，需重试（当前实现最多 3 次、间隔递增）。
- 请求量较大：每个知识点 `1 + 卡片数` 次请求；`hust course outline --tasks` 默认不启用，启用后并发数受 `--concurrency`（1–16，默认 4）限制。

## 8. inqseat 自习座位（`http://inqseat.mhub.hust.edu.cn`）

该服务无需 CAS 或 Cookie，直接返回 JSON。前端页面位于 `http://inqseat.mhub.hust.edu.cn/wechat`，接口统一前缀为 `/student-api/v1/mobile`，业务成功判定为 `code == 0`。

### 8.1 校区与教学楼总览

```http
GET http://inqseat.mhub.hust.edu.cn/student-api/v1/mobile/campus
→ data: ["主校区", "同济校区", "军山校区"]
```

```http
GET http://inqseat.mhub.hust.edu.cn/student-api/v1/mobile/home?campus=<校区名>
→ data.result[]: { building, exist, contain, ... }
```

- `exist` 为教学楼当前人数，`contain` 为座位总数；空余座位按 `contain - exist` 计算。
- 校区名必须使用 `/campus` 返回的完整名称，URL 查询参数需要正确编码。

### 8.2 教学楼教室明细

```http
GET http://inqseat.mhub.hust.edu.cn/student-api/v1/mobile/building/state?name=<教学楼名>
→ data.nowLesson, data.classroomData[]
```

- 响应中的 `nowLesson` 表示当前节次，可能为小数（如 `4.5` 表示课间）。
- `classroomData[]` 字段：`class_name`（教室）、`floor`、`contain`（座位数）、`exist`（当前人数，`-1` 表示暂无数据）、`states`（长度 12 的数组，`"1"` 表示有课，`"0"` 表示无课）。
- 当前节次为整数时，用 `states[nowLesson - 1]` 判断是否有课；有课时不将 `contain - exist` 作为可用空余座位；当前节次为小数时按课间处理。
- 未知教学楼或校区返回 `code: 0` 且列表为空，不返回错误。

## 9. 校园网门户（`hkwxy.hust.edu.cn`）

### 9.1 会话获取

- 校园网门户不直接接受 CAS Cookie，需要先通过 CAS 子系统登录换取 `hkwxy.hust.edu.cn` 域下 `JSESSIONID`。
- CAS 入口：

  ```text
  GET https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fhkwxy.hust.edu.cn%2Ftp_up%2Fv2%3Fm%3Dup
  ```

- 跟随重定向链：CAS 302 回调门户并携带 `ticket`，门户再跳转到 `/tp_up/v2?m=up`；登录成功后保存 `JSESSIONID`（路径通常为 `/tp_up`）。会话 Cookie 失效时（3xx、401/403 或出现 CAS 登录页标记）清除旧 `JSESSIONID`，重新 CAS 登录并重试一次。

### 9.2 套餐与流量使用情况

```http
GET https://hkwxy.hust.edu.cn/tp_up/apps/campusNetwork/servicePlan?item_id=undefined
Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8
Referer: https://hkwxy.hust.edu.cn/tp_up/v2?m=up
```

- 响应是服务端渲染 HTML，不是 JSON；业务数据位于多个 `div.main-panel-card` 内的 `div.panel-card-header > p.title-box`。
- `我的套餐` 面板按 `标签 / 值` 成对读取：`套餐`、`余额`、`到期时间`。
- `流量使用情况` 面板中，单项名称为一个 `p`（如 `免费流量`、`计费流量`、`不限使用流量`），后续 `p` 包含 `已用：<流量>` 与 `剩余<流量> / 共<流量>`；不限流量项可能没有剩余与总量字段。
- `hust balance net` 将套餐、余额、到期时间与各流量使用情况渲染为 `Card`；`--json` 输出同一卡片的 `entries` 结构。

### 9.3 全校电话查询

```http
POST https://hkwxy.hust.edu.cn/tp_up/apps/preferredPhoneNumber/list
Accept: application/json, text/plain, */*
Content-Type: application/json;charset=UTF-8
X-Requested-With: XMLHttpRequest
Referer: https://hkwxy.hust.edu.cn/tp_up/v2?m=up

{"keyword":"<关键字>","unitId":""}
```

- 会话与校园网套餐共用 hkwxy 门户的 `JSESSIONID`；会话失效时同样清除旧会话、通过 CAS 重新登录并重试一次。
- 响应为 JSON 数组；每条记录的 `UNIT_NAME` 为单位名称、`TELEPHONE` 为电话号码；`RESOURCE_ID`、`INDEX_KEY` 为服务端内部字段。
- `keyword` 为空字符串时返回全部记录；`unitId` 当前固定为空字符串。该接口不支持正则表达式。
- `hust phone --keyword <关键字>` 查询指定关键字；缺省返回全部记录并展示为 `单位名称 / 电话` 表格。

## 10. ecard 校园卡账单（`ecard.m.hust.edu.cn:81`）

### 10.1 会话获取

校园卡系统使用 `synjones-auth: bearer <JWT>` 请求头鉴权，JWT 来自 CAS 子系统登录后的重定向地址。

1. 进入校园卡 CAS 子系统入口：

   ```http
   GET http://ecard.m.hust.edu.cn:81/berserker-auth/cas/login/neusoftCas
       ?targetUrl=http%3A%2F%2Fecard.m.hust.edu.cn%3A81%2Fberserker-base%2Fredirect%3FappId%3D12%26type%3Dapp%26loginFrom%3Dh5%26synAccessSource%3Dh5
   ```

2. 跟随重定向链：入口 302 到 `pass.hust.edu.cn/cas/login?service=...`；CAS 凭据有效时 302 回校园卡回调并携带 `ticket`；回调依次设置 `SESSION`、`TGC` Cookie，并最终重定向到 `berserker-base/redirect?...&synjones-auth=<token>`。
3. 从重定向地址的 `synjones-auth` 参数提取 bearer 令牌；令牌保存在本地私有 Cookie 中（仅用于客户端生成请求头，不随普通 Cookie 发送）。
4. 令牌失效时接口返回 HTTP 401（JSON），清理旧令牌后重新执行上述 CAS 登录流程并重试一次。

### 10.2 账单分页查询

```http
GET http://ecard.m.hust.edu.cn:81/berserker-search/search/personal/turnover
    ?size=<每页条数>&current=<页码>&orderBy=jndatetime&synAccessSource=h5
synjones-auth: bearer <JWT>
synAccessSource: h5
```

- 响应为 JSON：`data.records` 为账单数组，`data.total`、`data.size`、`data.current`、`data.pages` 为分页信息。
- 业务成功判定为 `code == 200`；`tranamt`、`cardBalance` 单位为分，展示时换算为元。
- 单条账单关键字段：`jndatetimeStr`（本地交易时间）、`turnoverType`（交易类型，如消费/充值）、`toMerchant` / `resume`（商户或摘要）、`payName`（支付方式）、`consumeTypeName`（消费方式）、`locationName`（消费地点）、`orderId`（订单号）。
- `hust bill --page N --size N` 查询指定页，默认第 1 页、每页 20 条，每页上限 1000 条。
- 默认人类可读表格列顺序为 `摘要 / 类型 / 金额 / 余额 / 时间`；`--full` 追加 `支付方式 / 消费方式 / 地点 / 备注 / 订单号`，由表格按终端宽度自动收缩列宽。

## 11. petyxy 学校体育（`petyxy.hust.edu.cn`）

### 11.1 会话获取

- 体育平台业务页面位于 `/pft` 路径，凭证为路径 `/pft` 下的 `JSESSIONID`；另有 `/ggtypt` 路径的子系统会话 `JSESSIONID`。两者同名不同路径，必须按路径区分。
- 登录流程：
  1. 访问 `http://petyxy.hust.edu.cn/ggtypt/login?service=http%3A%2F%2Fpetyxy.hust.edu.cn%2Fpft%2Fapp%2Findex`，保存 `/ggtypt` 路径的 `JSESSIONID`；
  2. 访问 CAS 入口 `https://pass.hust.edu.cn/cas/login?service=http://petyxy.hust.edu.cn/ggtypt/dologin`；
  3. CAS 携带 `CASTGC` 有效时，302 经 `/ggtypt/dologin` 跳转到 `/pft/app/index?ticket=<uuid>`，落地页设置 `/pft` 路径的 `JSESSIONID`。
- 业务请求返回 3xx、401/403，或响应包含体育平台登录页标记时，清除旧会话并重新走上述流程后重试一次。

### 11.2 体测成绩页面

```http
GET http://petyxy.hust.edu.cn/pft/app/resultList?newPage=1
GET http://petyxy.hust.edu.cn/pft/app/resultList?periodId=<学期编号>
```

- `newPage=1` 返回页面默认的当前学期；`periodId` 对应页面顶部学期选择器的选项值（如 `2026`、`20252`）。
- 响应为服务端渲染 HTML，不是 JSON：
  - 顶部 `#pickerBtn` 文本为当前学期名称；
  - 每项成绩位于 `ul.sportContent li.cgCellItem`，`.cgCellItemLabel` 为项目名，`.cgCellItemRight` 为结果，`.cgCellItemMain .sportTestStatus` 为等级；部分项目结果格式为 `值 /得分`，如 `22.6 /100`、`4'30 /0/`；
  - 学期选择器的选项在页面脚本 `picker.setData([...])` 中，每项包含 `text` 与 `value`。
- `hust sport` 默认展示当前学期体测成绩，`--semester <ID>` 指定学期，`hust sport semesters` 列出可选学期。
- 人类可读表格标题包含学期名称、体测状态与总分；表格行不再重复输出 `体测状态` 与 `总分`。

## 12. register 学期注册（`register.hust.edu.cn`）

### 12.1 会话获取

- 注册系统不直接接受 CAS Cookie，需要先通过 CAS 子系统登录换取 `register.hust.edu.cn` 域下 `JSESSIONID`。
- CAS 入口：

  ```text
  GET https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fregister.hust.edu.cn%2Fcaslogin
  ```

- 跟随重定向链，CAS 回调 `/caslogin` 后保存注册系统 `JSESSIONID`；会话失效时（3xx、401/403 或出现登录页标记）清除旧 `JSESSIONID`，重新 CAS 登录并重试一次。

### 12.2 注册信息查询

```http
GET https://register.hust.edu.cn/Query/Zcztxx
Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8
```

- 响应是服务端渲染 HTML，不是 JSON；当前“我的注册状态”页面业务数据位于 `div.myRegStatus dl.statusItem div.season table`。
- 每个季节表格首行 `tr.th` 为表头（`学号`、`姓名`、`学期`、`状态`、`时间`），后续数据行对应 `td`；空的季节表只有表头。
- 状态单元格位于 `p.statusYes` 等元素中，可能包含图标字体私有区字符，解析时需过滤。
- 兼容“个人基本信息——注册信息”表格布局：`table.jbxxTab` 的 `thead th p.ch` 为中文表头，包含 `学期`、`注册状态`、`注册时间` 及可选 `班级`。
- `注册时间` 为空时按未记录时间处理，非空时按 `YYYY-MM-DD HH:MM:SS` 解析。
- `hust register` 默认展示 `学期 / 注册状态 / 注册时间`；若解析到 `班级` 字段则追加 `班级` 列。学号、姓名等个人字段不展示。

## 13. library 图书借阅（`lib.hust.edu.cn`）

### 13.1 会话获取

- 图书馆不直接接受 CAS Cookie，需要先通过 CAS 子系统登录换取图书馆会话；成功登录后设置 `SmartLibraryUserSessionCookie`、`SmartLibraryUserConstCookie`。
- CAS 入口：

  ```text
  GET https://pass.hust.edu.cn/cas/login?service=https%3a%2f%2flib.hust.edu.cn%2flogin
  ```

- 跟随重定向链，登录成功后保存图书馆 Cookie；业务请求返回 3xx、401/403 或出现 CAS 登录页标记时，清除旧图书馆会话 Cookie 后重新 CAS 登录并重试一次。

### 13.2 借阅信息接口

- 先请求借阅页面，读取隐藏字段 `hfldUserId` 与 `hfldUserKey`：

  ```http
  GET https://lib.hust.edu.cn/user/loan
  Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8
  ```

- 当前借阅：

  ```http
  GET https://lib.hust.edu.cn/api/v1/user/getCurrentBorrowList?t=<随机数>&query=<URL编码JSON>
  query={"UserID":"<hfldUserId>","UserKey":"<hfldUserKey>","SortField":"","SortType":""}
  ```

- 历史借阅：

  ```http
  GET https://lib.hust.edu.cn/api/v1/user/GetHistoryBorrowList?t=<随机数>&query=<URL编码JSON>
  query={"UserID":"<hfldUserId>","UserKey":"<hfldUserKey>","PageIndex":<页码>,"SortField":"","SortType":""}
  ```

- 响应为 JSON，`code == 200` 表示成功；`result.borrowBookList` 为借阅记录，当前借阅还包含 `borrowLimitCount`、`hasBorrowCount`。
- 无数据时 `result` 可能为 `null`（例如历史借阅为空且 `count` 为 `0`），应按空列表处理，而不是视为响应错误。
- 单条记录字段：`title`、`callNo`、`libraryLocation`、`borrowTime`、`shouldReturnTime`、`returnTime`、`renewCount`；日期可能为 `null` 或空字符串。
- `hust library`（别名 `lib`）默认查询当前借阅；`hust library current` 显式查询当前借阅；`hust library history [--page N]` 查询指定页的历史借阅。
- `?type=appointment`、`?type=outdate`、`?type=arrears` 对应的预约、超期、欠款接口尚未实现，相关 TODO 留待后续。

## 14. lost 失物招领（`hkwxy.hust.edu.cn`）

### 14.1 会话与接口

- 会话与校园网套餐、全校电话共用 hkwxy 门户的 `JSESSIONID`；会话失效时清除旧会话，通过 CAS 重新登录并重试一次。

```http
POST https://hkwxy.hust.edu.cn/tp_up/apps/lost/getInfopc
Accept: application/json, text/plain, */*
Content-Type: application/json;charset=UTF-8
X-Requested-With: XMLHttpRequest
Referer: https://hkwxy.hust.edu.cn/tp_up/v2?m=up
```

- 丢失启事（寻找中/已找到）：`{"SEARCH_CONTENT":"","STATUS":"0|1","TYPE":"0","pageNum":1,"pageSize":12}`
- 招领启事（招领中/已领走）：`{"SEARCH_CONTENT":"","STATUS":"0|1","TYPE":"1","pageNum":1,"pageSize":12}`
- 我的失物招领：`{"SEARCH_CONTENT":"","pageNum":1,"pageSize":12}`，不携带 `STATUS` 与 `TYPE`
- `STATUS`/`TYPE` 为字符串；`pageNum`/`pageSize` 为数字。

### 14.2 响应与输出

- 响应为 JSON 分页对象，包含 `pageNum`、`pageSize`、`total`、`pages`、`list`。
- 单条记录字段：`LOST_GOODS_NAME`（物品）、`LOST_LOCATION`（地点）、`LOST_TIME`（丢失/拾取时间，格式可为 `YYYY-MM-DD HH:MM` 或 `YYYY-MM-DD HH:MM:SS`）、`LOST_STATUS`（`0` 寻找中/招领中，`1` 已找到/已领走）、`LOST_INFO_TYPE`（`0` 丢失，`1` 招领）、`CONTACT_INFORMATION`、`LOST_GOODS_REMARK`；图片与用户头像暂不处理。
- `hust lost` 默认查询丢失启事；`hust lost missing` 显式查询丢失启事；`hust lost found` 查询招领启事；`hust lost mine` 查询本人发布记录。
- 全局选项：`--keyword <关键字>`、`--page <N>`（默认 1）、`--size <N>`（默认 12）、`--status active|closed`（仅丢失/招领查询生效）。

## 15. dekt 第二课堂成绩单（`dekt.hust.edu.cn`）

### 15.1 会话与登录

- 前端入口：`https://dekt.hust.edu.cn/`；未登录时跳转 `https://dekt.hust.edu.cn/2ke-backend/cas/login`，再跳转 CAS：`https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fdekt.hust.edu.cn%2F2ke-backend%2Fcas%2Flogin`。
- CAS 回调 `/2ke-backend/cas/login?ticket=...` 成功后，后端重定向到前端页面并在查询参数中携带 `token`；后续接口通过 `Authorization: <token>` 鉴权（不是 `Bearer` 前缀）。
- 登录令牌以私有 Cookie `__hust_cli_dekt_token` 存入会话 Cookie 容器，请求时由站点客户端读取并设置 `Authorization` 请求头。

### 15.2 成绩单接口

```http
GET https://dekt.hust.edu.cn/2ke-backend/student_activity/my_transcript
Accept: application/json, text/plain, */*
Authorization: <token>
```

- 成功响应：`{"code":0,"msg":"OK","data":{...},"timestamp":...}`；`code != 0` 按上游业务错误处理。
- 会话失效时 HTTP 状态仍可能为 200，响应体为 `{"code":401,"msg":"会话非法，请重新登录",...}`；据此触发清除旧令牌、重新 CAS 登录并重试一次。
- `data.student` 不使用；`data.summary` 取 `studyHours`（学时）与 `volunteerHours`（志愿时）展示在标题。
- 活动记录来自 `data.regularActivityRecords` 与 `data.volunteerActivityRecords`，合并展示：`activityName`（活动）、`activityType`（类别）、`activityStartTime`/`activityEndTime`（时间）、`studyHour`（学时）、`volunteerHours`（志愿时）。
- `hust volunteer grade` 查询第二课堂成绩单与志愿时长。

## 16. 调试观测与夹具

### 16.1 响应落盘

全局选项：

```text
hust --dump-dir <DIR> <command>
HUST_CLI_DUMP_DIR=<DIR> hust <command>
```

每个 HTTP 响应写入一对文件：

- `NNNN-<method>-<path_slug>.raw`：原始响应体；
- `NNNN-<method>-<path_slug>.json`：元数据（序号、方法、去掉查询参数的 URL、状态码、Content-Type、去掉查询参数的 Location、非敏感响应头）。

`Set-Cookie`、`Cookie`、`Authorization` 等敏感响应头不会写入元数据；查询参数中的 ticket/code 也不会落盘。落盘失败只记录警告，不影响命令执行。

### 16.2 测试夹具

- 夹具位于 `resources/tests/`，按 `common/`、`cas/`、`one/`、`mhub/`、`hubs/`、`sdhq/`、`smartcourse/`、`hkwxy/`、`inqseat/`、`ecard/`、`dekt/`、`petyxy/`、`register/`、`library/`、`lost/` 分组。
- 集成测试通过 `app/cli/tests/common/fixtures.rs::fixture("路径")` 读取，不在测试代码中硬编码大段响应。
- 夹具必须脱敏：不要包含真实 Cookie、票据、学号、姓名、房间号等个人信息。
- 新增协议或接口改版时：先用 `--dump-dir` 采集 → 人工脱敏 → 放入 `resources/tests/` → 更新本文档与 wiremock 测试。
