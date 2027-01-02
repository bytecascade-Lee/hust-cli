import { brand, links } from "./brand";

export const siteMeta = {
  title: "hust-cli — 华中科技大学校园服务命令行工具",
  description:
    "hust-cli 是社区维护的华中科技大学校园服务开源命令行工具，在终端查询课表、考试、成绩、校园卡、电费、图书馆与第二课堂，支持 Windows、macOS 与 Linux。",
  url: brand.siteUrl,
} as const;

export const navigation = [
  { label: "功能", href: "#features" },
  { label: "开始", href: "#start" },
  { label: "文档", href: "#docs" },
] as const;

export const hero = {
  kicker: "CLI",
  titleLead: "在终端里，完成",
  titleAccent: "HUST 校园服务",
  description:
    "课表、考试、成绩、校园卡、电费、图书馆与第二课堂 —— 一个命令，直接查。",
  primaryCta: "下载最新版本",
  secondaryCta: "查看使用说明",
} as const;

export const featuresHeading = {
  eyebrow: "功能",
  title: "日常查询，都在终端里",
  description:
    "按真实校园场景组织命令；表格输出适合直接阅读，加上 -\u2060-\u2060json 即可交给脚本与自动化。",
} as const;

export interface Step {
  title: string;
  description: string;
  command?: string;
}

export const gettingStarted = {
  eyebrow: "开始",
  title: "第一次使用，四步完成",
  description:
    "当前只提供便携版 zip/tgz，没有一键安装脚本；下载、解压并加入 PATH 后即可运行。",
  steps: [
    {
      title: "下载",
      description:
        "访问 GitHub Releases 或 CNB Releases，按操作系统和架构下载对应的便携版 zip/tgz。",
    },
    {
      title: "准备可执行文件",
      description:
        "解压下载包，将 `hust` 加\u2060入\u00a0`PATH`，使用 `hust --help`\u00a0进行验证。",
      command: "hust --help",
    },
    {
      title: "登录",
      description:
        "运行登录命令，按照提示通过 HUSTPass CAS 扫码完成登录，会话凭据保存在本地。",
      command: "hust auth login",
    },
    {
      title: "运行",
      description: "查看今日课表，或查询本周与整学期课表。",
      command: "hust schedule today",
    },
  ] satisfies readonly Step[],
  note: "注意：当前暂无自动安装脚本，也未实现自动更新；更新时请重新从 Releases 页面下载并替换可执行文件。",
} as const;

export type ResourceIcon =
  "book" | "list" | "shield" | "package" | "cnb" | "support";

export interface Resource {
  icon: ResourceIcon;
  title: string;
  description: string;
  href: string;
}

export const resourcesHeading = {
  eyebrow: "文档",
  title: "文档与资源",
} as const;

export const resources: readonly Resource[] = [
  {
    icon: "book",
    title: "使用说明",
    description: "安装、登录、常用命令、Shell 补全与 man page。",
    href: links.docs.usage,
  },
  {
    icon: "list",
    title: "命令参考",
    description: "完整子命令、参数、默认值与全局选项。",
    href: links.docs.reference,
  },
  {
    icon: "shield",
    title: "第三方许可证",
    description: "项目依赖的第三方组件与许可证声明。",
    href: links.docs.thirdPartyNotices,
  },
  {
    icon: "package",
    title: "GitHub Releases",
    description: "查看全部版本与各平台附件。",
    href: links.releases,
  },
  {
    icon: "cnb",
    title: "CNB Releases",
    description: "在 CNB 查看全部版本与各平台附件。",
    href: links.cnbReleases,
  },
  {
    icon: "support",
    title: "Issues / PR",
    description: "报告问题、提交建议或讨论使用体验。",
    href: links.issues,
  },
] as const;

export const faqHeading = {
  title: "常见问题",
  description: "关于登录、数据、平台与更新的常见疑问。",
} as const;
