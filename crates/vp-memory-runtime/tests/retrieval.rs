//! 记忆检索的行为测试。
//!
//! 记忆运行时此前只有 `select`（按类型取已确认的记忆），
//! 没有按文本检索——所以对话里的 `memory_selection` 恒为空，
//! 数字人「用记忆说话」这条主线只完成了一半。
//!
//! 召回是**确定性**的：查询与记忆正文的二元组重合度。
//! 本机的模型供应方是本地 mock 供应方，拿它判「这条记忆相不相关」
//! 只会得到像模像样的假分数（`docs/kernel.md` §13.5 的同一条道理）。

use vp_domain::memory::{MemoryItem, MemoryKind};
use vp_memory_runtime::runtime::MemoryRuntime;

mod common;

/// 一个假的记忆仓储：只实现检索要用的那几个方法。
struct 假记忆仓储 {
    items: Vec<MemoryItem>,
}

impl 假记忆仓储 {
    fn new(items: Vec<MemoryItem>) -> Self {
        Self { items }
    }
}

impl vp_domain::ports::MemoryRepository for 假记忆仓储 {
    fn save_item(&self, _item: &MemoryItem) -> Result<(), vp_domain::ports::RepositoryError> {
        Ok(())
    }

    fn load_item(
        &self,
        memory_id: &str,
    ) -> Result<Option<MemoryItem>, vp_domain::ports::RepositoryError> {
        Ok(self
            .items
            .iter()
            .find(|item| item.memory_id == memory_id)
            .cloned())
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &vp_domain::memory::MemoryFilter,
    ) -> Result<Vec<MemoryItem>, vp_domain::ports::RepositoryError> {
        let mut items: Vec<MemoryItem> = self
            .items
            .iter()
            .filter(|item| item.person_id == person_id)
            .cloned()
            .collect();
        if let Some(状态) = filter.status {
            items.retain(|item| item.status == 状态);
        }
        Ok(items)
    }

    fn delete_item(&self, _memory_id: &str) -> Result<(), vp_domain::ports::RepositoryError> {
        Ok(())
    }

    fn append_event(
        &self,
        _event: &vp_domain::memory::MemoryEvent,
    ) -> Result<(), vp_domain::ports::RepositoryError> {
        Ok(())
    }

    fn list_events(
        &self,
        _memory_id: &str,
    ) -> Result<Vec<vp_domain::memory::MemoryEvent>, vp_domain::ports::RepositoryError> {
        Ok(Vec::new())
    }

    fn save_source(
        &self,
        _source: &vp_domain::memory::MemorySource,
    ) -> Result<(), vp_domain::ports::RepositoryError> {
        Ok(())
    }

    fn list_sources(
        &self,
        _memory_id: &str,
    ) -> Result<Vec<vp_domain::memory::MemorySource>, vp_domain::ports::RepositoryError> {
        Ok(Vec::new())
    }
}

/// 一条已确认的记忆。
fn 记忆(id: &str, 内容: &str) -> MemoryItem {
    指定类型的记忆(id, MemoryKind::Experience, 内容)
}

/// 一条指定类型的已确认记忆。
fn 指定类型的记忆(id: &str, 类型: MemoryKind, 内容: &str) -> MemoryItem {
    let mut item = MemoryItem::new("v-people-growdu", id, 类型, 内容)
        .expect("记忆参数应当合法");
    item.confirm("测试审核人").expect("确认应当成功");
    item
}

/// 一条还没确认的候选。
fn 候选(id: &str, 内容: &str) -> MemoryItem {
    MemoryItem::new("v-people-growdu", id, MemoryKind::Experience, 内容)
        .expect("记忆参数应当合法")
}

fn 运行时(items: Vec<MemoryItem>) -> MemoryRuntime<'static> {
    // 仓储借用 items；用 Box::leak 让它活到测试结束。
    let 仓储 = Box::leak(Box::new(假记忆仓储::new(items)));
    MemoryRuntime::new(仓储)
}

#[test]
fn 检索能按文本挑出相关记忆() {
    let 运行时 = 运行时(vec![
        记忆("mem-1", "用户长期研究 PostgreSQL 内核，关注逻辑解码与执行器"),
        记忆("mem-2", "用户喜欢简洁的技术文章，不要营销腔"),
    ]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "讲讲 PostgreSQL 的逻辑解码", &[], 5)
        .expect("检索应当成功");

    assert_eq!(命中.len(), 1, "只该挑出相关的那条");
    assert_eq!(命中[0].memory_id, "mem-1");
}

#[test]
fn 检索只取已确认的记忆() {
    let 运行时 = 运行时(vec![候选("mem-candidate", "这条还没确认，说的也是逻辑解码")]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "逻辑解码", &[], 5)
        .expect("检索应当成功");

    assert!(命中.is_empty(), "待确认的候选不是长期记忆");
}

#[test]
fn 检索不相关的挑不出来() {
    let 运行时 = 运行时(vec![记忆("mem-1", "用户喜欢简洁的技术文章")]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "今天天气怎么样", &[], 5)
        .expect("检索应当成功");

    assert!(命中.is_empty(), "没有重合就等于没命中");
}

#[test]
fn 检索按条数截断() {
    let 运行时 = 运行时(vec![
        记忆("mem-1", "用户研究 PostgreSQL 内核"),
        记忆("mem-2", "用户研究 PostgreSQL 存储引擎"),
        记忆("mem-3", "用户研究 PostgreSQL 复制"),
    ]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "PostgreSQL", &[], 2)
        .expect("检索应当成功");

    assert_eq!(命中.len(), 2);
}

#[test]
fn 检索结果按相关度排序() {
    let 运行时 = 运行时(vec![
        记忆("mem-1", "PostgreSQL"),
        记忆("mem-2", "PostgreSQL 内核与逻辑解码的执行器实现细节"),
    ]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "PostgreSQL 逻辑解码", &[], 5)
        .expect("检索应当成功");

    assert_eq!(命中.len(), 2);
    assert_eq!(
        命中[0].memory_id, "mem-2",
        "重合度高的排前面"
    );
}

#[test]
fn 空查询不召回任何东西() {
    let 运行时 = 运行时(vec![记忆("mem-1", "用户研究 PostgreSQL 内核")]);

    let 命中 = 运行时
        .retrieve("v-people-growdu", "   ", &[], 5)
        .expect("检索应当成功");

    assert!(命中.is_empty());
}

#[test]
fn 检索只带范围内的记忆类型() {
    let 运行时 = 运行时(vec![
        指定类型的记忆("mem-exp", MemoryKind::Experience, "用户研究 PostgreSQL 内核，关注逻辑解码"),
        指定类型的记忆("mem-pref", MemoryKind::Preference, "用户偏好：逻辑解码的文章要简洁"),
    ]);

    let 命中 = 运行时
        .retrieve(
            "v-people-growdu",
            "逻辑解码",
            &[MemoryKind::Experience],
            5,
        )
        .expect("检索应当成功");

    assert_eq!(命中.len(), 1, "只该带范围内的类型");
    assert_eq!(命中[0].memory_id, "mem-exp");
}
