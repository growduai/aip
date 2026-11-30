import { invoke } from '@tauri-apps/api/core';

import contract from '../../contract/chat.json';
import type { KnowledgeClaimRef, Task } from './model';

/**
 * 对话相关的数据结构。
 *
 * 字段名沿用 `vp_domain::conversation` 的 snake_case 序列化结果，
 * 与后端逐字对应。
 */

/** 消息角色。 */
export type MessageRole = 'user' | 'assistant' | 'system' | 'tool';

/** 一段对话。 */
export interface Conversation {
  conversation_id: string;
  person_id: string;
  title: string | null;
  created_at: string;
  updated_at: string;
}

/** 一条消息。 */
export interface Message {
  message_id: string;
  conversation_id: string;
  role: MessageRole;
  content: string;
  citations: KnowledgeClaimRef[];
  task_id: string | null;
  seq: number;
  created_at: string;
}

/** 一轮对话的结果。 */
export interface ChatTurn {
  conversation: Conversation;
  user_message: Message;
  assistant_message: Message;
  task: Task;
}

/** 列出全部会话。 */
export async function fetchConversations(): Promise<Conversation[]> {
  return await invoke<Conversation[]>(contract.commands.list);
}

/** 开一段对话。 */
export async function createConversation(title?: string): Promise<Conversation> {
  return await invoke<Conversation>(contract.commands.create, { title: title ?? null });
}

/** 读出某个会话的消息。 */
export async function fetchMessages(conversationId: string): Promise<Message[]> {
  return await invoke<Message[]>(contract.commands.messages, { conversationId });
}

/** 发一条消息。 */
export async function sendMessage(
  conversationId: string,
  content: string,
  skillId?: string,
): Promise<ChatTurn> {
  return await invoke<ChatTurn>(contract.commands.send, { conversationId, content, skillId });
}
