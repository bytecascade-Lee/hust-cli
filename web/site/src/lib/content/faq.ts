export interface FaqItem {
  question: string;
  answer: string;
}

export const faq: readonly FaqItem[] = [
  {
    question: "需要登录吗？",
    answer:
      "需要。首次使用运行 `hust auth login` 扫码登录 HUSTPass CAS，会话保存在本地；不再使用时可用 `hust auth logout` 删除。",
  },
  {
    question: "我的数据会上传到哪里？",
    answer:
      "hust 在你的终端本地运行，使用本地保存的会话直接请求学校相关服务；查询结果打印在终端，不会经过本站点。本站点不收集登录凭据、Cookie 或会话，也不加载访问统计脚本。",
  },
  {
    question: "支持什么平台？",
    answer:
      "支持 Windows、macOS 与 Linux，均提供 x64 和 arm64 架构。下载便携版 zip/tgz 后解压，将 `hust` 加入 PATH 即可。",
  },
  {
    question: "怎么更新？",
    answer:
      "当前暂未实现自动更新，请从 GitHub Releases 或 CNB Releases 下载新版本 zip/tgz，解压后替换旧的可执行文件。",
  },
  {
    question: "--json 能做什么？",
    answer:
      "`--json` 是全局选项，会把输出切换为机器可读的 JSON，适合脚本和 `jq` 等工具处理；例如 `hust schedule today --json`。",
  },
  {
    question: "遇到问题在哪里反馈？",
    answer:
      "在 GitHub Issues 提交问题，建议附上 `hust info` 的输出、复现步骤和脱敏后的日志；请不要公开 Cookie、Token、二维码或含个人信息的输出。",
  },
];
