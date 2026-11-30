import type { FormEvent } from 'react';

/**
 * 全局唯一输入框。
 *
 * 主界面与对话页共用这一个组件——「一个输入框」是界面的主线，
 * 两处各写一个就变成两个入口，用户又得判断该去哪说话。
 *
 * 组件本身只管长什么样，不管发出去做什么：那是 `useChat` 的事。
 */
export interface GlobalInputProps {
  /** 输入框的 id。 */
  id: string;
  /** 无障碍名称。 */
  label: string;
  /** 输入框的内容。 */
  value: string;
  /** 改内容。 */
  onChange: (值: string) => void;
  /** 提交。 */
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  /** 正在生成：这时不能重复发送。 */
  sending: boolean;
  /** 占位提示。 */
  placeholder?: string;
}

/** 全局唯一输入框。 */
export function GlobalInput({
  id,
  label,
  value,
  onChange,
  onSubmit,
  sending,
  placeholder,
}: GlobalInputProps) {
  return (
    <form className="chat-composer" onSubmit={onSubmit}>
      <label htmlFor={id}>{label}</label>
      <textarea
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder={placeholder}
      />
      <button type="submit" disabled={sending}>
        {sending ? '生成中' : '发送'}
      </button>
    </form>
  );
}
