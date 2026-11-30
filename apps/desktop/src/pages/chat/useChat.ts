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
import type { KnowledgeClaimRef } from '../../services/model';

/**
 * 会话状态与动作。
 *
 * **主界面与对话页共用这一套**：主界面是枢纽，对话页是它的完整展开。
 * 两边看到的必须是同一份会话——不然同一个问题在两个地方答案不一样，
 * 用户会以为有两套记忆。
 */
export interface 会话 {
  /** 全部会话。 */
  conversations: Conversation[];
  /** 当前会话标识。 */
  current: string | null;
  /** 当前会话的消息。 */
  messages: Message[];
  /** 最近一次执行的任务详情（含上下文快照）。 */
  detail: TaskDetail | null;
  /** 错误提示。 */
  notice: string;
  /** 输入框的内容。 */
  input: string;
  /** 正在生成。 */
  sending: boolean;
  /** 改输入框的内容。 */
  setInput: (值: string) => void;
  /** 切到另一段会话。 */
  切换会话: (conversationId: string) => Promise<void>;
  /** 开一段新会话。 */
  新会话: () => Promise<void>;
  /** 发送输入框里的内容。 */
  发送: (event: FormEvent<HTMLFormElement>) => Promise<void>;
  /** 最近一条助手回复引用的知识。 */
  引用: KnowledgeClaimRef[];
}

/** 最近一条助手回复引用的知识。 */
function use引用(messages: Message[]) {
  return useMemo(() => {
    const last = [...messages].reverse().find((message) => message.role === 'assistant');
    return last?.citations ?? [];
  }, [messages]);
}

/** 会话状态与动作。 */
export function useChat(skillId?: string | null): 会话 {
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

  const 切换会话 = useCallback(async (conversationId: string) => {
    setCurrent(conversationId);
    setDetail(null);
    setNotice('');
  }, []);

  const 新会话 = useCallback(async () => {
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
  }, [刷新会话]);

  const 发送 = useCallback(
    async (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const content = input.trim();
      if (content === '' || current === null || sending) {
        return;
      }

      setSending(true);
      setNotice('');
      try {
        const 回合 = await sendMessage(current, content, skillId ?? undefined);
        setMessages(await fetchMessages(current));
        setConversations(await 刷新会话());
        setInput('');
        setDetail(await fetchTaskDetail(回合.task.task_id));
      } catch (错误) {
        setNotice(`发送失败：${错误 instanceof Error ? 错误.message : String(错误)}`);
      } finally {
        setSending(false);
      }
    },
    [input, current, sending, 刷新会话, skillId],
  );

  const 引用 = use引用(messages);

  return {
    conversations,
    current,
    messages,
    detail,
    notice,
    input,
    sending,
    setInput,
    切换会话,
    新会话,
    发送,
    引用,
  };
}
