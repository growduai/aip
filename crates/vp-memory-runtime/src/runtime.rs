//! 记忆运行时。
//!
//! 依据 `docs/kernel.md` §2.2.5：记忆的**自动提取**允许，**自动写入**必须经人工确认。
//! 因此运行时提供两条分开的路：`propose` 只产出待确认候选，
//! `confirm` 才把记忆写进长期记忆。
//!
//! 依据 `docs/kernel.md` §2.2.2：记忆不承载可独立核验的外部事实，
//! 这类内容由分类器标出来之后走知识库，运行时直接拒收。
//!
//! 运行时只依赖 `vp_domain::ports` 里的仓储接口，不接触具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

use vp_domain::conversation::Message;
use vp_domain::memory::{
    MemoryEvent, MemoryEventType, MemoryFilter, MemoryItem, MemoryItemError, MemoryKind,
    MemorySource, MemoryStatus,
};
use vp_domain::ports::{MemoryRepository, RepositoryError};

use crate::conflict::{detect_conflicts, MemoryConflict};
use crate::extract::提取候选;

/// 记忆运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("记忆条目参数不合法：{0}")]
    InvalidItem(#[from] MemoryItemError),

    #[error("找不到记忆：{0}")]
    NotFound(String),

    #[error("这条内容是可独立核验的外部事实，应当进知识库而不是记忆")]
    BelongsToKnowledge,
}

/// 记忆候选的分类结果。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryTriage {
    /// 交互经验与上下文，可以进记忆。
    #[default]
    Experience,
    /// 可独立核验的外部事实，应当走知识库。
    ExternalFact,
}

/// 记忆候选。
#[derive(Debug, Clone)]
pub struct MemoryProposal {
    /// 归属的数字人。
    pub person_id: String,
    /// 记忆类型（六类之一）。
    pub memory_type: MemoryKind,
    /// 记忆内容。
    pub content: String,
    /// 提取时给出的置信度。
    pub confidence: Option<f64>,
    /// 分类结果。
    pub triage: MemoryTriage,
    /// 来源：这条记忆是从哪儿来的。
    pub source: MemorySource,
}

/// 一次提取的结果。
///
/// 除了候选条目，还带着**命中的规则名**与**来源消息标识**：
/// 事后回看这条候选是怎么来的，要能一眼看出命中了哪条规则、
/// 出自哪条消息——溯源链不断。
#[derive(Debug, Clone)]
pub struct MemoryExtraction {
    /// 落库的候选条目，状态是待确认。
    pub item: MemoryItem,
    /// 命中的规则名。
    pub rule: String,
    /// 来源消息标识。
    pub source_message_id: String,
}

/// 记忆运行时。
pub struct MemoryRuntime<'a> {
    repo: &'a dyn MemoryRepository,
}

impl<'a> MemoryRuntime<'a> {
    pub fn new(repo: &'a dyn MemoryRepository) -> Self {
        Self { repo }
    }

    /// 生成一条记忆候选。
    ///
    /// 候选落在待确认态，尚未进入长期记忆。外部事实直接拒收。
    pub fn propose(&self, proposal: MemoryProposal) -> Result<MemoryItem, MemoryError> {
        if proposal.triage == MemoryTriage::ExternalFact {
            return Err(MemoryError::BelongsToKnowledge);
        }

        let memory_id = format!("m-{}", uuid::Uuid::new_v4());
        let mut item = MemoryItem::new(
            proposal.person_id.clone(),
            memory_id.clone(),
            proposal.memory_type,
            proposal.content.clone(),
        )?;
        item.confidence = proposal.confidence;

        self.repo.save_item(&item)?;
        self.repo.save_source(&MemorySource {
            source_id: format!("{memory_id}:source"),
            memory_id: memory_id.clone(),
            kind: proposal.source.kind.clone(),
            reference: proposal.source.reference.clone(),
            occurred_at: proposal.source.occurred_at,
        })?;
        self.append_event(
            &memory_id,
            MemoryEventType::Created,
            None,
            Some("auto".to_string()),
        )?;

        Ok(item)
    }

    /// 从一段会话里提取记忆候选。
    ///
    /// 依据 `docs/kernel.md` §2.2.5：自动提取允许，自动写入必须经人工确认——
    /// 这里只把候选落成**待确认**条目，`confirm` 才让它进长期记忆。
    ///
    /// 已经存在的同样内容不再重复提：同一句话反复提取只会堆候选，
    /// 记忆页上的待确认列表会被垃圾淹没。
    pub fn 从消息提取(
        &self,
        person_id: &str,
        messages: &[Message],
    ) -> Result<Vec<MemoryExtraction>, MemoryError> {
        let 候选列表 = 提取候选(messages);
        if 候选列表.is_empty() {
            return Ok(Vec::new());
        }

        let 已有 = self.repo.list_items(person_id, &MemoryFilter::new())?;
        let mut 结果: Vec<MemoryExtraction> = Vec::new();

        for 候选 in 候选列表 {
            if 已有.iter().any(|条目| 条目.content == 候选.content) {
                continue;
            }

            let memory_id = format!("m-{}", uuid::Uuid::new_v4());
            let mut item = MemoryItem::new(
                person_id.to_string(),
                memory_id.clone(),
                候选.memory_type,
                候选.content.clone(),
            )?;
            item.confidence = Some(候选.confidence);

            self.repo.save_item(&item)?;
            self.repo.save_source(&MemorySource {
                source_id: format!("{memory_id}:source"),
                memory_id: memory_id.clone(),
                // 来源类别是「对话」：候选出自哪段会话里的哪条消息。
                kind: "conversation".to_string(),
                reference: Some(候选.source_message_id.clone()),
                occurred_at: 候选.occurred_at,
            })?;
            // 事件载荷写规则名：事后能看出这条候选命中了哪条规则。
            self.append_event(
                &memory_id,
                MemoryEventType::Created,
                Some(候选.rule.clone()),
                Some("auto".to_string()),
            )?;

            结果.push(MemoryExtraction {
                item,
                rule: 候选.rule,
                source_message_id: 候选.source_message_id,
            });
        }

        Ok(结果)
    }

    /// 人工确认候选，写入长期记忆。
    ///
    /// 没有确认人不算确认——自动提取的记忆不能自己把自己写进去。
    pub fn confirm(&self, memory_id: &str, confirmed_by: &str) -> Result<MemoryItem, MemoryError> {
        let mut item = self.load(memory_id)?;
        item.confirm(confirmed_by)?;
        self.repo.save_item(&item)?;
        self.append_event(
            memory_id,
            MemoryEventType::Confirmed,
            None,
            Some(confirmed_by.to_string()),
        )?;
        Ok(item)
    }

    /// 拒绝候选：删除条目并留下删除事件。
    pub fn reject(&self, memory_id: &str, actor: &str) -> Result<(), MemoryError> {
        self.load(memory_id)?;
        self.append_event(
            memory_id,
            MemoryEventType::Deleted,
            None,
            Some(actor.to_string()),
        )?;
        self.repo.delete_item(memory_id)?;
        Ok(())
    }

    /// 修订记忆内容。
    ///
    /// 已确认的记忆被修订后退回待确认，要重新确认才能继续留在长期记忆里。
    pub fn revise(
        &self,
        memory_id: &str,
        content: &str,
        actor: &str,
    ) -> Result<MemoryItem, MemoryError> {
        let mut item = self.load(memory_id)?;
        item.revise(content)?;
        self.repo.save_item(&item)?;
        self.append_event(
            memory_id,
            MemoryEventType::Revised,
            Some(content.to_string()),
            Some(actor.to_string()),
        )?;
        Ok(item)
    }

    /// 标记记忆失效。
    pub fn expire(&self, memory_id: &str, actor: &str) -> Result<(), MemoryError> {
        let mut item = self.load(memory_id)?;
        item.mark_expired()?;
        self.repo.save_item(&item)?;
        self.append_event(
            memory_id,
            MemoryEventType::Expired,
            None,
            Some(actor.to_string()),
        )?;
        Ok(())
    }

    /// 删除一条记忆：标记为已失效，并留下一条删除事件。
    ///
    /// **不物理删行**：记忆事件与来源对条目是级联删除的
    /// （`migrations/001_initial.sql`），硬删会把「谁在什么时候删的」
    /// 一起抹掉——删完就再也说不清了。删除落在 `expired` 状态上：
    /// kernel 的记忆生命周期里没有物理删除态（`docs/kernel.md` §4.4）。
    ///
    /// 事件类型记 `deleted`，跟「标记失效」的 `expired` 区分得开——
    /// 记忆事件里能看出这条是用户主动删的。
    ///
    /// 删过一遍的记忆再删一次不算错：用户点两下不该红。
    pub fn delete(&self, memory_id: &str, actor: &str) -> Result<MemoryItem, MemoryError> {
        let mut item = self.load(memory_id)?;
        if item.status == MemoryStatus::Expired {
            return Ok(item);
        }
        item.mark_expired()?;
        self.repo.save_item(&item)?;
        self.append_event(
            memory_id,
            MemoryEventType::Deleted,
            None,
            Some(actor.to_string()),
        )?;
        Ok(item)
    }

    /// 合并记忆：把一条记忆标记为已被另一条取代。
    pub fn merge(
        &self,
        memory_id: &str,
        into_id: &str,
        actor: &str,
    ) -> Result<(), MemoryError> {
        let mut item = self.load(memory_id)?;
        item.supersede()?;
        self.repo.save_item(&item)?;
        self.append_event(
            memory_id,
            MemoryEventType::Merged,
            Some(into_id.to_string()),
            Some(actor.to_string()),
        )?;
        Ok(())
    }

    /// 裁决一对冲突：保留 keep_id，处置另一条。
    ///
    /// 处置规则：
    /// - 被保留的那条若是待确认候选，先由人工确认——保留就是让它进长期记忆；
    /// - 被处置的那条若是待确认候选，直接拒绝（它还没进长期记忆）；
    /// - 被处置的那条若是已确认记忆，标记为被保留的那条取代。
    ///
    /// 每一步都留下事件，裁决过程可回溯。
    pub fn resolve_conflict(
        &self,
        keep_id: &str,
        drop_id: &str,
        actor: &str,
    ) -> Result<(), MemoryError> {
        let keep = self.load(keep_id)?;
        let drop = self.load(drop_id)?;

        if keep.status == MemoryStatus::Candidate {
            self.confirm(keep_id, actor)?;
        }

        if drop.status == MemoryStatus::Candidate {
            self.reject(drop_id, actor)?;
        } else {
            self.merge(drop_id, keep_id, actor)?;
        }
        Ok(())
    }

    /// 选出进入上下文的记忆。
    ///
    /// 只取已经人工确认的记忆：待确认的候选不是长期记忆。
    pub fn select(
        &self,
        person_id: &str,
        types: &[MemoryKind],
        limit: usize,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        // 只取已经人工确认的记忆：待确认的候选不是长期记忆。
        let filter = MemoryFilter::new().with_status(MemoryStatus::Confirmed);
        let mut items = self.repo.list_items(person_id, &filter)?;

        // 类型可能在仓储里是逐个条件，这里统一按类型集合过滤。
        if !types.is_empty() {
            items.retain(|item| types.contains(&item.memory_type));
        }
        items.truncate(limit);
        Ok(items)
    }

    /// 按文本检索记忆。
    ///
    /// 召回是**确定性**的：查询与记忆正文的二元组重合度。
    /// 本机的模型供应方是本地 mock 供应方，拿它判「这条记忆相不相关」
    /// 只会得到像模像样的假分数——同一套道理，评测那边也一样
    /// （`docs/kernel.md` §13.5）。
    ///
    /// 只取已经人工确认的记忆：待确认的候选不是长期记忆。
    pub fn retrieve(
        &self,
        person_id: &str,
        text: &str,
        types: &[MemoryKind],
        limit: usize,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        let 查询词 = 二元组(text);
        if 查询词.is_empty() {
            return Ok(Vec::new());
        }

        let filter = MemoryFilter::new().with_status(MemoryStatus::Confirmed);
        let mut 命中: Vec<(usize, MemoryItem)> = Vec::new();

        for item in self.repo.list_items(person_id, &filter)? {
            // 类型范围：用户选了就只带这些类型，没选就都带。
            if !types.is_empty() && !types.contains(&item.memory_type) {
                continue;
            }
            let 正文词 = 二元组(&item.content);
            if 正文词.is_empty() {
                continue;
            }
            let 重合 = 查询词.iter().filter(|词| 正文词.contains(*词)).count();
            if 重合 == 0 {
                continue;
            }
            命中.push((重合, item));
        }

        // 重合多的排前面；一样多时新的排前面。
        命中.sort_by(|左, 右| {
            右.0.cmp(&左.0).then_with(|| 右.1.updated_at.cmp(&左.1.updated_at))
        });
        命中.truncate(limit);
        Ok(命中.into_iter().map(|(_, item)| item).collect())
    }

    /// 找出互相矛盾的记忆候选对。
    ///
    /// 依据 `docs/kernel.md` §4.4 的「冲突识别」职责：这里只做确定性召回，
    /// 判定权归人——系统不自动改写也不自动删除任何记忆。
    pub fn detect_conflicts(&self, person_id: &str) -> Result<Vec<MemoryConflict>, MemoryError> {
        let items = self.repo.list_items(person_id, &MemoryFilter::new())?;
        Ok(detect_conflicts(&items))
    }

    /// 读出一条记忆。
    fn load(&self, memory_id: &str) -> Result<MemoryItem, MemoryError> {
        self.repo
            .load_item(memory_id)?
            .ok_or_else(|| MemoryError::NotFound(memory_id.to_string()))
    }

    /// 追加一条事件。
    fn append_event(
        &self,
        memory_id: &str,
        event_type: MemoryEventType,
        payload: Option<String>,
        actor: Option<String>,
    ) -> Result<(), MemoryError> {
        self.repo.append_event(&MemoryEvent {
            event_id: format!("e-{}", uuid::Uuid::new_v4()),
            memory_id: memory_id.to_string(),
            event_type,
            payload,
            actor,
            occurred_at: chrono::Utc::now(),
        })?;
        Ok(())
    }
}

/// 文本的二元组集合。
///
/// 中文没有空格，按词切分不可靠；相邻两字的重合度
/// 既能对上中文，也能对上英文，是不依赖分词器的确定性做法。
fn 二元组(文本: &str) -> std::collections::BTreeSet<String> {
    let 字符: Vec<char> = 文本.chars().filter(|c| !c.is_whitespace()).collect();
    let mut 结果 = std::collections::BTreeSet::new();
    for 窗口 in 字符.windows(2) {
        结果.insert(窗口.iter().collect());
    }
    结果
}
