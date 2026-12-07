//! 文本清洗。
//!
//! 依据 `docs/kernel.md` §2.7.1：导入流程在切块之前先做内容提取与文本清洗。
//! 清洗必须是确定性的——同一份来源每次清洗结果一样，来源追踪才成立。

/// 清洗文本。
///
/// 做三件事：统一换行符、去掉行尾空白、把连续空行压成一个空行。
/// 首尾的空行也去掉。
pub fn clean_text(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");

    let mut lines: Vec<&str> = Vec::with_capacity(normalized.len());
    let mut blank_run = 0usize;
    for line in normalized.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank_run += 1;
            // 最多留一个空行，多余的丢掉，段落分隔因此稳定成空一行。
            if blank_run > 1 {
                continue;
            }
            lines.push("");
        } else {
            blank_run = 0;
            lines.push(line);
        }
    }

    let first = lines.iter().position(|line| !line.is_empty());
    let last = lines.iter().rposition(|line| !line.is_empty());
    match (first, last) {
        (Some(first), Some(last)) => lines[first..=last].join("\n"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 清洗是幂等的() {
        let once = clean_text("第一段\r\n\r\n\r\n第二段  \n");
        assert_eq!(clean_text(&once), once, "清洗两次结果应当一样");
    }

    #[test]
    fn 空文本清洗后还是空() {
        assert_eq!(clean_text(""), "");
        assert_eq!(clean_text("\n\n\n"), "");
    }

    #[test]
    fn 段落之间保持一个空行() {
        assert_eq!(clean_text("甲\n\n\n乙"), "甲\n\n乙");
    }
}
