//! 无竖线表格（可选序号列）

use serde_json::{Value, json};

use super::icons::{ICON_EMPTY, ICON_SECTION};
use super::theme::Theme;
use super::{Render, display_width, pad_left, pad_right, truncate};

/// 表格输出
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// 仅供人类可读渲染使用的行；`None` 时与 `rows` 相同
    display_rows: Option<Vec<Vec<String>>>,
    /// `None` 不显示序号列；`Some(n)` 从 n 开始编号
    pub index: Option<i32>,
}

impl Table {
    pub fn new(
        title: impl Into<String>,
        headers: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            title: title.into(),
            headers: headers.into_iter().map(Into::into).collect(),
            rows: Vec::new(),
            display_rows: None,
            index: None,
        }
    }

    pub fn row(mut self, row: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.push_row(row);
        self
    }

    /// 添加一行，并单独指定人类可读渲染使用的显示内容；JSON 仍输出原始行
    pub fn row_with_display(
        mut self,
        row: impl IntoIterator<Item = impl Into<String>>,
        display: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let row = row.into_iter().map(Into::into).collect::<Vec<_>>();
        let display = display.into_iter().map(Into::into).collect::<Vec<_>>();
        let mut display_rows = self
            .display_rows
            .take()
            .unwrap_or_else(|| self.rows.clone());
        self.rows.push(row);
        display_rows.push(display);
        self.display_rows = Some(display_rows);
        self
    }

    pub fn push_row(&mut self, row: impl IntoIterator<Item = impl Into<String>>) {
        let row = row.into_iter().map(Into::into).collect::<Vec<_>>();
        if let Some(display_rows) = &mut self.display_rows {
            display_rows.push(row.clone());
        }
        self.rows.push(row);
    }

    fn human_rows(&self) -> &[Vec<String>] {
        self.display_rows.as_deref().unwrap_or(&self.rows)
    }

    pub fn index(mut self, start: i32) -> Self {
        self.index = Some(start);
        self
    }

    fn title_line(&self, theme: &Theme, available: usize, content_width: usize) -> String {
        let icon_width = display_width(ICON_SECTION);
        let title = truncate(&self.title, available.saturating_sub(icon_width + 1));
        let plain_width = if title.is_empty() {
            icon_width
        } else {
            icon_width + 1 + display_width(&title)
        };
        let left = content_width.saturating_sub(plain_width) / 2;
        let styled = if title.is_empty() {
            theme.title(ICON_SECTION)
        } else {
            format!("{} {}", theme.title(ICON_SECTION), theme.title(&title))
        };
        format!("  {}{}", " ".repeat(left), styled)
    }
}

impl Render for Table {
    fn human(&self, theme: &Theme, width: usize) -> String {
        let available = width.saturating_sub(2).max(20);
        let rows = self.human_rows();

        if rows.is_empty() {
            let content_width = display_width(ICON_EMPTY) + 1 + display_width("暂无数据");
            return [
                self.title_line(theme, available, content_width),
                String::new(),
                format!("  {} {}", theme.muted(ICON_EMPTY), theme.muted("暂无数据")),
            ]
            .join("\n");
        }

        let has_index = self.index.is_some();
        let column_count = self.headers.len() + usize::from(has_index);
        if column_count == 0 {
            return self.title_line(theme, available, available);
        }

        let mut widths = vec![0usize; column_count];
        if let Some(start) = self.index {
            widths[0] = display_width("序号").max(
                rows.iter()
                    .enumerate()
                    .map(|(i, _)| display_width(&(start + i as i32).to_string()))
                    .max()
                    .unwrap_or(0),
            );
        }
        let header_offset = usize::from(has_index);
        for (col, header) in self.headers.iter().enumerate() {
            widths[header_offset + col] = display_width(header);
        }
        for (row_index, row) in rows.iter().enumerate() {
            if let Some(start) = self.index {
                widths[0] = widths[0].max(display_width(&(start + row_index as i32).to_string()));
            }
            for (col, cell) in row.iter().take(self.headers.len()).enumerate() {
                widths[header_offset + col] = widths[header_offset + col].max(display_width(cell));
            }
        }

        let separator_width = separator_width(column_count, has_index);
        let available_columns = available.saturating_sub(separator_width);
        fit_widths(&mut widths, available_columns);
        let content_width = widths.iter().sum::<usize>() + separator_width;

        let mut lines = vec![
            self.title_line(theme, available, content_width),
            String::new(),
        ];

        let mut header_cells = Vec::with_capacity(column_count);
        if has_index {
            header_cells.push(pad_right("序号", widths[0]));
        }
        for (col, header) in self.headers.iter().enumerate() {
            let col_width = widths[header_offset + col];
            header_cells.push(pad_right(&truncate(header, col_width), col_width));
        }
        lines.push(format_row(header_cells, has_index, theme, true));

        let rest_width = widths[header_offset..].iter().sum::<usize>()
            + 2 * (self.headers.len().saturating_sub(1));
        let separator_line = if has_index {
            format!(
                "{}{}{}",
                "─".repeat(widths[0] + 1),
                "┼",
                "─".repeat(rest_width + 1)
            )
        } else {
            "─".repeat(rest_width)
        };
        lines.push(format!("  {}", theme.border(&separator_line)));

        for (row_index, row) in rows.iter().enumerate() {
            let mut cells = Vec::with_capacity(column_count);
            if let Some(start) = self.index {
                cells.push(pad_left(&(start + row_index as i32).to_string(), widths[0]));
            }
            for col in 0..self.headers.len() {
                let col_width = widths[header_offset + col];
                let cell = row.get(col).map(String::as_str).unwrap_or("");
                cells.push(pad_right(&truncate(cell, col_width), col_width));
            }
            lines.push(format_row(cells, has_index, theme, false));
        }
        // 输出表格后空一行
        lines.push("".to_string());

        lines.join("\n")
    }

    fn json(&self) -> Value {
        json!({
            "title": self.title,
            "headers": self.headers,
            "rows": self.rows,
            "index": self.index,
        })
    }
}

fn separator_width(column_count: usize, has_index: bool) -> usize {
    if column_count <= 1 {
        return 0;
    }
    if has_index {
        3 + 2 * (column_count - 2)
    } else {
        2 * (column_count - 1)
    }
}

fn fit_widths(widths: &mut [usize], available: usize) {
    let min_width = 2usize;
    let mut total = widths.iter().sum::<usize>();
    while total > available {
        let Some((index, _)) = widths
            .iter()
            .enumerate()
            .filter(|(_, width)| **width > min_width)
            .max_by_key(|(_, width)| **width)
        else {
            break;
        };
        widths[index] -= 1;
        total -= 1;
    }
}

fn format_row(cells: Vec<String>, has_index: bool, theme: &Theme, is_header: bool) -> String {
    let mut line = String::from("  ");
    for (col, cell) in cells.into_iter().enumerate() {
        if col > 0 {
            if has_index && col == 1 {
                line.push_str(&theme.border(" │ "));
            } else {
                line.push_str("  ");
            }
        }
        let styled = if is_header {
            theme.table_header(&cell)
        } else if has_index && col == 0 {
            theme.table_index(&cell)
        } else {
            cell
        };
        line.push_str(&styled);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_table_with_index_column_and_separator() {
        let table = Table::new("考试安排", ["课程", "时间"])
            .index(1)
            .row(["高等数学", "2026-05-30 上午"])
            .row(["大学物理", "2026-06-02 下午"]);
        let text = table.human(&Theme::NoColor, 80);
        assert!(text.contains("考试安排"), "{text}");
        assert!(text.contains("序号 │ 课程"), "{text}");
        assert!(text.contains("  1 │ 高等数学"), "{text}");
        assert!(text.contains("  2 │ 大学物理"), "{text}");
    }

    #[test]
    fn table_title_is_centered_above_table_with_blank_line() {
        let table = Table::new("考试安排", ["课程", "时间"]).row(["高等数学", "2026-05-30 上午"]);
        let text = table.human(&Theme::NoColor, 80);
        let mut lines = text.lines();
        let title = lines.next().unwrap();
        assert!(title.starts_with("      "), "标题应相对表格居中：{title:?}");
        assert_eq!(lines.next(), Some(""));
    }

    #[test]
    fn table_without_index_has_no_divider() {
        let table = Table::new("学期", ["代码", "名称"]).row(["20252", "第二学期"]);
        let text = table.human(&Theme::NoColor, 80);
        assert!(!text.contains('│'), "{text}");
        assert!(text.contains("代码"), "{text}");
        assert!(text.contains("名称"), "{text}");
        assert!(text.contains("20252"), "{text}");
    }

    #[test]
    fn table_uses_display_rows_only_for_human_output() {
        let table = Table::new("余额", ["类型", "余额"])
            .row_with_display(["电费", "82.90 度"], ["电费", "￥48.08"]);
        let human = table.human(&Theme::NoColor, 80);
        assert!(human.contains("￥48.08"), "{human}");
        assert!(!human.contains("82.90 度"), "{human}");
        assert_eq!(table.json()["rows"][0][1], "82.90 度");
    }

    #[test]
    fn table_json_keeps_index_start() {
        let table = Table::new("考试", ["课程"]).index(1).row(["高等数学"]);
        let value = table.json();
        assert_eq!(value["index"], 1);
        assert_eq!(value["headers"][0], "课程");
        assert_eq!(value["rows"][0][0], "高等数学");
    }
}
