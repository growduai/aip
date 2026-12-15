import { GlobalInput } from '../../components/layout/GlobalInput';
import { EmptyState } from '../../components/common/EmptyState';
import { 渲染正文 } from '../../app/markdown';
import { MessageFeedback } from './MessageFeedback';
import { useChat } from './useChat';

/**
 * 对话页面。
 *
 * 布局依据 `docs/ui.md` §4.2：左边主聊天区，右边上下文面板。
 * 右侧面板展示的是**这一次对话实际用的上下文**——
 * 人格版本、知识快照、引用到的知识、记忆选择与模型，都取自
 * 那次执行冻结下来的上下文快照，不是界面上另编的一套说法。
 *
 * **数字人的回复按 Markdown 渲染**（`docs/ui.md` §4.2.3）：它写的是技术文章，
 * 代码块与表格原样摊开才是能读的样子。用户自己发的那句话是原样显示的——
 * 那是人的话，不是它写的稿，不必当稿子排版。
 *
 * 这是主界面的**会话视图**：主界面（`/`）是枢纽，这里是它的完整展开。
 * 两边共用 `useChat`，所以看到的会话是同一份。
 */
export function ChatPage() {
  const chat = useChat();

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
            <button type="button" onClick={() => void chat.新会话()}>
              新会话
            </button>
            {chat.conversations.length === 0 ? (
              // 打开应用时会自动建第一个会话，所以空着多半还在载入；
              // 载入失败了原因在上方提示里——这里不把失败说成没有。
              <EmptyState
                标题="还没有会话"
                说明="打开应用时会自动建第一个会话——这里空着多半还在载入，失败的原因看上方提示"
              />
            ) : (
              <ul className="chat-conversation-list">
                {chat.conversations.map((conversation) => (
                  <li key={conversation.conversation_id}>
                    <button
                      type="button"
                      aria-pressed={chat.current === conversation.conversation_id}
                      onClick={() => void chat.切换会话(conversation.conversation_id)}
                    >
                      {conversation.title ?? '未命名会话'}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>

          {chat.notice !== '' ? <p className="chat-notice">{chat.notice}</p> : null}

          {chat.messages.length === 0 ? (
            // 新会话的第一屏：告诉用户从哪儿开口，别让空墙挂着。
            <EmptyState
              标题="这段对话还没有消息"
              说明="在下面的输入框发第一条，回复就来了"
            />
          ) : (
          <ul className="chat-messages">
            {chat.messages.map((message) => (
              <li key={message.message_id} className={`chat-message chat-message-${message.role}`}>
                <p className="chat-message-role">
                  {message.role === 'user' ? '我' : '数字人'}
                </p>
                {message.role === 'assistant' ? (
                  // 数字人的回复是稿子：按 Markdown 摊开。
                  <div className="chat-message-content chat-message-markdown">
                    {渲染正文(message.content)}
                  </div>
                ) : (
                  <p className="chat-message-content">{message.content}</p>
                )}
                {message.citations.length > 0 ? (
                  <p className="chat-message-citations">
                    引用：{message.citations.map((claim) => claim.knowledge_id).join('、')}
                  </p>
                ) : null}
                {message.role === 'assistant' && chat.current !== null ? (
                  <MessageFeedback message={message} conversationId={chat.current} />
                ) : null}
              </li>
            ))}
          </ul>
          )}

          <GlobalInput
            id="chat-input"
            label="输入问题"
            value={chat.input}
            onChange={chat.setInput}
            onSubmit={(event) => void chat.发送(event)}
            sending={chat.sending}
          />
        </section>

        <section className="page-region" aria-label="上下文面板">
          <h2 className="page-region-title">对话上下文</h2>

          <dl className="chat-context">
            <dt>人格版本</dt>
            <dd>{chat.detail?.context?.persona_release_id ?? '尚未发起对话'}</dd>

            <dt>知识检索</dt>
            <dd>{chat.detail?.context ? '已启用' : '尚未发起对话'}</dd>

            <dt>知识快照</dt>
            <dd>{chat.detail?.context?.knowledge_snapshot_id ?? '尚未发起对话'}</dd>

            <dt>引用知识</dt>
            <dd>
              {chat.引用.length > 0
                ? chat.引用.map((claim) => claim.knowledge_id).join('、')
                : '本次回答没有引用'}
            </dd>

            <dt>记忆信息</dt>
            <dd>
              {chat.detail?.context && chat.detail.context.memory_selection.length > 0
                ? chat.detail.context.memory_selection.map((item) => item.memory_id).join('、')
                : '本次回答未使用长期记忆'}
            </dd>

            <dt>模型信息</dt>
            <dd>
              {chat.detail?.context
                ? `${chat.detail.context.provider_id} / ${chat.detail.context.model_id}${
                    chat.detail.context.model_version ? ` / ${chat.detail.context.model_version}` : ''
                  }`
                : '尚未发起对话'}
            </dd>

            <dt>提示模板</dt>
            <dd>{chat.detail?.context?.prompt_template_version ?? '尚未发起对话'}</dd>
          </dl>
        </section>
      </div>
    </div>
  );
}
