// The line shown when a message could not be decrypted, and where it belongs.
export type DecryptNotice = { text: string; chat: number | null };

/**
 * A message that could not be read is the one thing that must never look like silence. It is announced on the chat list -
 * the screen that is always there - and it carries the chat it belongs to, so it can be dropped once that chat is opened
 * rather than following the person into every conversation and going on claiming a message is unreadable long after they
 * asked for it again.
 */
export function decryptNotice(user: string, chats: { id: number; peer: string }[]): DecryptNotice {
  return {
    text: `A message from ${user} could not be decrypted. Ask them to send it again.`,
    chat: chats.find((c) => c.peer === user)?.id ?? null,
  };
}
