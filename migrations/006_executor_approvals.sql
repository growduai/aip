-- ============================================================
-- 执行器的批准（006）
--
-- 依据 kernel.md §2.9.1：有外部副作用的动作必须有人点头。
-- 点头这件事要留痕——批准过什么、谁批的、什么时候批的。
--
-- **批准是一次性的**：consumed_at 记下用掉的时间。
-- 批准「发这一篇」不等于「批准以后都发」。
-- ============================================================

CREATE TABLE executor_approvals (
    approval_id TEXT PRIMARY KEY,
    person_id   TEXT NOT NULL,
    channel_id  TEXT NOT NULL,
    subject_id  TEXT NOT NULL,
    approved_by TEXT NOT NULL,
    approved_at TEXT NOT NULL,
    consumed_at TEXT
);

CREATE INDEX idx_executor_approvals_subject
    ON executor_approvals (person_id, channel_id, subject_id);
