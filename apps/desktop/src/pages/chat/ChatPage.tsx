import { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react';

import {
  createConversation,
  fetchConversations,
  fetchMessages,
  sendMessage,
  type Conversation,
  type Message,
} from '../../services/chat';
import { fetchTaskDetail, type TaskDetail } from '../../services/task';
import { MessageFeedback } from './MessageFeedback';

/**
 * 对话页面。
 *
 * 布局依据 `ui.md` §4.2：左边主聊天区，右边上下文面板。
 * 右侧面板展示的是**这一次对话实际用的上下文**——
 * 人格版本、知识快照、引用到的知识、记忆选择与模型，都取自
 * 那次执行冻结下来的上下文快照，不是界面上另编的一套说法。
 */
export function ChatPage() {
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [current, setCurrent] = useState<string | null>(null);
  const [messages, setMessages] = useState<Message[]>([]);
  const [detail, setDetail] = useState<TaskDetail | null>(null);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState('');

  const 刷新会话 = useCallback(async () => {
    const list = await fetchConversations();
    setConversations(list);
    return list;
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const list = await 刷新会话();
        if (list.length > 0) {
          setCurrent(list[0].conversation_id);
          return;
        }
        const conversation = await createConversation();
        setConversations([conversation]);
        setCurrent(conversation.conversation_id);
      } catch (错误) {
        setNotice(`打开会话失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    })();
  }, [刷新会话]);

  useEffect(() => {
    if (current === null) {
      return;
    }
    void (async () => {
      try {
        setMessages(await fetchMessages(current));
      } catch (错误) {
        setNotice(`读取消息失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      }
    })();
  }, [current]);

  async function 切换会话(conversationId: string) {
    setCurrent(conversationId);
    setDetail(null);
    setNotice('');
  }

  async function 新会话() {
    try {
      const conversation = await createConversation();
      setConversations(await 刷新会话());
      setCurrent(conversation.conversation_id);
      setMessages([]);
      setDetail(null);
      setNotice('');
    } catch (错误) {
      setNotice(`新建会话失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    }
  }

  async function 发送(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const content = input.trim();
    if (content === '' || current === null || sending) {
      return;
    }

    setSending(true);
    setNotice('');
    try {
      const 回合 = await sendMessage(current, content);
      setMessages(await fetchMessages(current));
      setConversations(await 刷新会话());
      setInput('');
      setDetail(await fetchTaskDetail(回合.task.task_id));
    } catch (错误) {
      setNotice(`发送失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
    } finally {
      setSending(false);
    }
  }

  const 上下文 = detail?.context ?? null;
  const 引用 = useMemo(() => {
    const last = [...messages].reverse().find((message) => message.role === 'assistant');
    return last?.citations ?? [];
  }, [messages]);

  return (
    <div className="page">
      <header className="page-header">
        <h1 className="page-title">与数字人交流</h1>
        <p className="page-description">多轮对话，每条回复都能看到它引用了哪些知识。</p>
      </header>

      <div className="page-layout page-layout-chat">
        <section className="page-region" aria-label="主聊天区">
          <h2 className="page-region-title">主聊天区</h2>

          <div className="chat-conversations">
            <button type="button" onClick={() => void 新会话()}>
              新会话
            </button>
            <ul className="chat-conversation-list">
              {conversations.map((conversation) => (
                <li key={conversation.conversation_id}>
                  <button
                    type="button"
                    aria-pressed={current === conversation.conversation_id}
                    onClick={() => void 切换会话(conversation.conversation_id)}
                  >
                    {conversation.title ?? '未命名会话'}
                  </button>
                </li>
              ))}
            </ul>
          </div>

          {notice !== '' ? <p className="chat-notice">{notice}</p> : null}

          <ul className="chat-messages">
            {messages.map((message) => (
              <li key={message.message_id} className={`chat-message chat-message-${message.role}`}>
                <p className="chat-message-role">
                  {message.role === 'user' ? '我' : '数字人'}
                </p>
                <p className="chat-message-content">{message.content}</p>
                {message.citations.length > 0 ? (
                  <p className="chat-message-citations">
                    引用：{message.citations.map((claim) => claim.knowledge_id).join('、')}
                  </p>
                ) : null}
                {message.role === 'assistant' && current !== null ? (
                  <MessageFeedback message={message} conversationId={current} />
                ) : null}
              </li>
            ))}
          </ul>

          <form className="chat-composer" onSubmit={发送}>
            <label htmlFor="chat-input">输入问题</label>
            <textarea
              id="chat-input"
              value={input}
              onChange={(event) => setInput(event.target.value)}
            />
            <button type="submit" disabled={sending}>
              {sending ? '生成中' : '发送'}
            </button>
          </form>
        </section>

        <section className="page-region" aria-label="上下文面板">
          <h2 className="page-region-title">对话上下文</h2>

          <dl className="chat-context">
            <dt>人格版本</dt>
            <dd>{上下文?.persona_release_id ?? '尚未发起对话'}</dd>

            <dt>知识检索</dt>
            <dd>{上下文 ? '已启用' : '尚未发起对话'}</dd>

            <dt>知识快照</dt>
            <dd>{上下文?.knowledge_snapshot_id ?? '尚未发起对话'}</dd>

            <dt>引用知识</dt>
            <dd>
              {引用.length > 0 ? 引用.map((claim) => claim.knowledge_id).join('、') : '本次回答没有引用'}
            </dd>

            <dt>记忆信息</dt>
            <dd>
              {上下文 && 上下文.memory_selection.length > 0
                ? 上下文.memory_selection.map((item) => item.memory_id).join('、')
                : '本次回答未使用长期记忆'}
            </dd>

            <dt>模型信息</dt>
            <dd>
              {上下文
                ? `${上下文.provider_id} / ${上下文.model_id}${
                    上下文.model_version ? ` / ${上下文.model_version}` : ''
                  }`
                : '尚未发起对话'}
            </dd>

            <dt>提示模板</dt>
            <dd>{上下文?.prompt_template_version ?? '尚未发起对话'}</dd>
          </dl>
        </section>
      </div>
    </div>
  );
}
