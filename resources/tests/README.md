# 测试夹具

本目录保存协议测试使用的脱敏响应样本，路径按子系统分组：

- `common/`：登录页、落地页等通用响应
- `cas/`：HUSTPass CAS 扫码登录响应
- `one/`：one.hust.edu.cn OAuth2、用户信息、场景与余额响应
- `mhub/`：mhub.hust.edu.cn 学期、考试、成绩响应
- `hubs/`：hubs.hust.edu.cn 课表响应
- `sdhq/`：sdhq.hust.edu.cn 电费 WebService 响应
- `smartcourse/`：smartcourse.hust.edu.cn 作业列表、我学的课、学习进度、章节目录与任务点 HTML/JSON 响应
- `hkwxy/`：hkwxy.hust.edu.cn 校园网套餐与流量使用情况 HTML 页面、全校电话 JSON 响应
- `inqseat/`：inqseat.mhub.hust.edu.cn 自习座位查询的校区、教学楼与教室状态响应
- `ecard/`：ecard.m.hust.edu.cn 校园卡消费与充值账单响应
- `dekt/`：dekt.hust.edu.cn 第二课堂成绩单响应
- `petyxy/`：petyxy.hust.edu.cn 学校体育体测成绩 HTML 页面
- `register/`：register.hust.edu.cn 学期注册信息 HTML 页面
- `library/`：lib.hust.edu.cn 图书借阅页面与当前/历史借阅记录响应
- `lost/`：hkwxy.hust.edu.cn 失物招领丢失、招领与个人记录响应

约定：

1. 文件名使用小写蛇形命名，并保留原始扩展名（`.json`、`.html`、`.xml`、`.txt`）。
2. 夹具应保留完整响应结构，便于后续新增字段时复用；所有真实身份、账号、商户、地点、备注等个人数据必须脱敏。
3. 新增接口时先落夹具，再写解析测试；测试通过 `app/cli/tests/common/fixtures.rs` 读取，不在测试代码里继续硬编码大段响应。
4. 真实环境可用 `hust --dump-dir <DIR> <command>` 或 `HUST_CLI_DUMP_DIR=<DIR>` 把响应原样落盘，人工脱敏后再整理到本目录。
