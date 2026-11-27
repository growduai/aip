//! 会话与消息仓储的 SQLite 实现。
//!
//! 消息按会话内顺序号排列，顺序号是续写多轮对话时唯一的次序依据。
//! 消息的引用来源存 JSON 数组，读回来还是同一组知识条目与切片。

use rusqlite::Connection;
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::conversation::{Conversation, Message, MessageRole};
use vp_domain::ports::{ConversationRepository, RepositoryError};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 基于 SQLite 的会话与消息仓储。
pub struct SqliteConversationRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteConversationRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl ConversationRepository for SqliteConversationRepository<'_> {
    fn save_conversation(&self, conversation: &Conversation) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO conversations
                    (conversation_id, person_id, title, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(conversation_id) DO UPDATE SET
                    title      = excluded.title,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    conversation.conversation_id,
                    conversation.person_id,
                    conversation.title,
                    format_time(conversation.created_at),
                    format_time(conversation.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<Conversation>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT conversation_id, person_id, title, created_at, updated_at
                 FROM conversations WHERE conversation_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([conversation_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_conversation(row)?))
    }

    fn list_conversations(&self, person_id: &str) -> Result<Vec<Conversation>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT conversation_id, person_id, title, created_at, updated_at
                 FROM conversations
                 WHERE person_id = ?1
                 ORDER BY updated_at DESC, conversation_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_conversation(row)?);
        }
        Ok(结果)
    }

    fn append_message(&self, message: &Message) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO messages
                    (message_id, conversation_id, role, content, citations, task_id, seq, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(message_id) DO UPDATE SET
                    content   = excluded.content,
                    citations = excluded.citations,
                    task_id   = excluded.task_id",
                rusqlite::params![
                    message.message_id,
                    message.conversation_id,
                    message.role.as_str(),
                    message.content,
                    to_json(&message.citations)?,
                    message.task_id,
                    message.seq,
                    format_time(message.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_messages(&self, conversation_id: &str) -> Result<Vec<Message>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT message_id, conversation_id, role, content, citations, task_id, seq,
                        created_at
                 FROM messages
                 WHERE conversation_id = ?1
                 ORDER BY seq, message_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([conversation_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_message(row)?);
        }
        Ok(结果)
    }

    fn last_message(&self, conversation_id: &str) -> Result<Option<Message>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT message_id, conversation_id, role, content, citations, task_id, seq,
                        created_at
                 FROM messages
                 WHERE conversation_id = ?1
                 ORDER BY seq DESC, message_id DESC
                 LIMIT 1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([conversation_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_message(row)?))
    }
}

/// 从一行结果读出会话。
fn read_conversation(row: &rusqlite::Row<'_>) -> Result<Conversation, RepositoryError> {
    let created_at: String = row.get(3).map_err(storage_err)?;
    let updated_at: String = row.get(4).map_err(storage_err)?;

    Ok(Conversation {
        conversation_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        title: row.get(2).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 从一行结果读出消息。
fn read_message(row: &rusqlite::Row<'_>) -> Result<Message, RepositoryError> {
    let role: String = row.get(2).map_err(storage_err)?;
    let citations: Option<String> = row.get(4).map_err(storage_err)?;
    let created_at: String = row.get(7).map_err(storage_err)?;

    Ok(Message {
        message_id: row.get(0).map_err(storage_err)?,
        conversation_id: row.get(1).map_err(storage_err)?,
        role: MessageRole::parse(&role)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        content: row.get(3).map_err(storage_err)?,
        citations: match citations {
            Some(text) => from_json::<Vec<KnowledgeClaimRef>>(&text)?,
            None => Vec::new(),
        },
        task_id: row.get(5).map_err(storage_err)?,
        seq: row.get(6).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
    })
}
