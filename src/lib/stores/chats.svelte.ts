export interface Chat {
  id: number
  projectId: number | null
  title: string
  updatedAt: number
}

export const chats = $state({
  items: [] as Chat[],
  activeId: null as number | null,
  streaming: false,
})

export function getActiveChat(): Chat | null {
  return chats.items.find((chat) => chat.id === chats.activeId) ?? null
}

/// Global chats are the ones with no project; project chats live under it.
export function globalChats(): Chat[] {
  return chats.items.filter((chat) => chat.projectId === null)
}
