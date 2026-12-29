// Which unread counts feed the title, and how they add up.
/**
 * The chats whose counts the title is the sum of: every chat, archived or not. A title with no number reads as "nothing is
 * waiting", and putting a chat out of the way is not a promise that nothing arrived in it - so the archive is counted too,
 * and its own rows carry their counts so the number is never hidden from the title that includes it.
 */
export function countedChats<T extends { id: number }>(visible: T[], archived: T[]): T[] {
  return [...visible, ...archived.filter((a) => !visible.some((v) => v.id === a.id))];
}

export function totalUnread(unread: Record<number, number>): number {
  return Object.values(unread).reduce((a, b) => a + b, 0);
}
