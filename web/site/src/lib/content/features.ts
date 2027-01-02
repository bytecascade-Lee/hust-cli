export type FeatureIcon = "calendar" | "graduation" | "campus" | "script";

export interface Feature {
  icon: FeatureIcon;
  title: string;
  description: string;
  commands: readonly string[];
}

export const features: readonly Feature[] = [
  {
    icon: "calendar",
    title: "每天先看一眼",
    description: "出门前确认今天的课程安排，顺便看看校园卡、网费和电费余额。",
    commands: ["hust schedule today", "hust balance"],
  },
  {
    icon: "graduation",
    title: "学期节点不慌",
    description: "成绩、考试安排、全校课程与作业进度，需要时一次查清。",
    commands: ["hust grade all", "hust course search C++"],
  },
  {
    icon: "campus",
    title: "校园生活",
    description:
      "图书馆借阅情况、空闲教室、自习座位、失物招领与第二课堂成绩单，少跑几个网页。",
    commands: ["hust library current", "hust seat"],
  },
  {
    icon: "script",
    title: "脚本与自动化",
    description:
      "全局 --json 输出机器可读结果，配合 Shell 补全、man page 与 --no-color 融入工作流。",
    commands: ["hust schedule today --json"],
  },
];
