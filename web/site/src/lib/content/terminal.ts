export type TerminalTone = "title" | "head" | "rule" | "muted";

export interface TerminalLine {
  text: string;
  tone?: TerminalTone;
}

export interface TerminalBlock {
  command: string;
  lines: readonly TerminalLine[];
}

export const terminalExample: readonly TerminalBlock[] = [
  {
    command: "hust schedule today",
    lines: [
      { text: "                课表 · 2026-03-18", tone: "title" },
      { text: "  序号  节次   课程         教室          教师", tone: "head" },
      {
        text: "  ────  ─────  ───────────  ────────────  ──────",
        tone: "rule",
      },
      { text: "  1     1-2    Python程序…  东十二楼201   张老师" },
      { text: "  2     3-4    大学物理     东九楼C102    李老师" },
      { text: "  3     7-8    微积分（B）  东九楼B203    王老师" },
    ],
  },
  {
    command: "hust balance",
    lines: [
      { text: "       余额", tone: "title" },
      { text: "  类型      余额", tone: "head" },
      { text: "  ────────  ─────────", tone: "rule" },
      { text: "  校园卡    ￥128.50" },
      { text: "  网费      ￥20.00" },
      { text: "  电费      未配置", tone: "muted" },
    ],
  },
];
