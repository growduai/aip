import { useState, type FormEvent } from 'react';

import type { Message } from '../../services/chat';
import { submitAnswerFeedback, type FeedbackSource } from '../../services/evolution';
import { importKnowledge } from '../../services/knowledge';
import { proposeMemory } from '../../services/memory';

/**
 * 一条数字人回复下面的消息反馈条。
 *
 * 六个动作来自 `docs/ui.md` §4.2.3：有帮助、没有帮助、修改回答、
 * 加入知识库、生成记忆、提交人格改进建议。
 *
 * 反馈的**来源**由动作决定，**分类**由后台判定并允许人工纠正——
 * 两者在界面上不混为一谈（`docs/ui.md` §4.7.4）：这里只管来源，
 * 分类在进化页的反馈详情里展示与纠正。
 *
 * 有帮助 / 没有帮助 / 修改回答 / 提交人格改进建议会落成反馈事件，
 * 它们进的是人格成长闭环；加入知识库与生成记忆各走各的流水线：
 * 前者存知识条目，后者落记忆候选（还要人确认，`docs/ui.md` §4.2.3）。
 */

/** 反馈条的属性。 */
interface 反馈条属性 {
  /** 被反馈的那条回复。 */
  message: Message;
  /** 这条回复属于哪段会话。 */
  conversationId: string;
}

/** 反馈的类型。 */
type 编辑器 = 'edit' | 'suggest' | null;

/** 知识条目的类型（`docs/ui.md` §3.4 知识分类）。 */
const 知识类型 = '技术笔记';

/** 摘要最多取多少字。 */
const 摘要长度 = 24;

export function MessageFeedback({ message, conversationId }: 反馈条属性) {
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const [editor, setEditor] = useState<编辑器>(null);
  const [draft, setDraft] = useState('');

  /** 这条回复的出处：知识条目与记忆候选都指回它。 */
  const 出处 = `chat://${conversationId}/${message.message_id}`;

  /** 记一条反馈事件。 */
  async function 记反馈(source: FeedbackSource, text: string, 成功: string) {
    setBusy(true);
    try {
      await submitAnswerFeedback(conversationId, message.message_id, source, text, 'user');
      setNote(成功);
    } catch (error: unknown) {
      setNote(`反馈提交失败：${error instanceof Error ? error.message : String(error)}`);
    } finally {
      setBusy(false);
    }
  }

  /** 把这条回答存进知识库。 */
  async function 入知识库() {
    setBusy(true);
    try {
      const 摘要 =
        message.content.length > 摘要长度
          ? `${message.content.slice(0, 摘要长度)}…`
          : message.content;
      await importKnowledge({
        title: `对话回答：${摘要}`,
        type: 知识类型,
        content: message.content,
        source_uri: 出处,
      });
      setNote('已加入知识库，等待核验');
    } catch (error: unknown) {
      setNote(`加入知识库失败：${error instanceof Error ? error.message : String(error)}`);
    } finally {
      setBusy(false);
    }
  }

  /** 把这次交互落成记忆候选。 */
  async function 生成记忆() {
    setBusy(true);
    try {
      await proposeMemory({
        type: 'interaction',
        content: message.content,
        source_kind: 'chat',
        source_reference: 出处,
      });
      setNote('已生成记忆候选，等待确认');
    } catch (error: unknown) {
      setNote(`生成记忆失败：${error instanceof Error ? error.message : String(error)}`);
    } finally {
      setBusy(false);
    }
  }

  /** 提交改写：原回答与改写后的内容一起留证。 */
  async function 提交改写(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const 改写 = draft.trim();
    if (改写 === '') {
      return;
    }
    await 记反馈(
      'answer_edit',
      `原回答：${message.content}\n改写为：${改写}`,
      '改写已记入反馈',
    );
    setEditor(null);
    setDraft('');
  }

  /** 提交改进建议。 */
  async function 提交建议(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const 建议 = draft.trim();
    if (建议 === '') {
      return;
    }
    await 记反馈('user_suggestion', 建议, '改进建议已记入反馈');
    setEditor(null);
    setDraft('');
  }

  const 输入框编号 = `chat-feedback-${message.message_id}`;

  return (
    <div className="chat-feedback">
      <div className="chat-feedback-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() => void 记反馈('answer_rating', '有帮助', '已记入反馈')}
        >
          有帮助
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void 记反馈('answer_rating', '没有帮助', '已记入反馈')}
        >
          没有帮助
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setEditor('edit');
            setDraft('');
          }}
        >
          修改回答
        </button>
        <button type="button" disabled={busy} onClick={() => void 入知识库()}>
          加入知识库
        </button>
        <button type="button" disabled={busy} onClick={() => void 生成记忆()}>
          生成记忆
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setEditor('suggest');
            setDraft('');
          }}
        >
          提交人格改进建议
        </button>
      </div>

      {editor === 'edit' ? (
        <form className="chat-feedback-editor" onSubmit={提交改写}>
          <label htmlFor={输入框编号}>改写后的回答</label>
          <textarea
            id={输入框编号}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
          />
          <button type="submit">提交修改</button>
        </form>
      ) : null}

      {editor === 'suggest' ? (
        <form className="chat-feedback-editor" onSubmit={提交建议}>
          <label htmlFor={输入框编号}>改进建议</label>
          <textarea
            id={输入框编号}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
          />
          <button type="submit">提交建议</button>
        </form>
      ) : null}

      {note !== '' ? <p className="chat-feedback-note">{note}</p> : null}
    </div>
  );
}
