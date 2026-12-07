import { useSyncExternalStore } from 'react'

// Small external store: a proxy notifies only the subscribers of its own store.
// The old Svelte version had the same fine-grained behaviour through $state.
export interface Store {
  subscribe(listener: () => void): () => void
  snapshot(): number
}

type Notifier = () => void

function wrap<T>(value: T, notify: Notifier, proxies: WeakMap<object, object>): T {
  if (typeof value !== 'object' || value === null) return value
  const cached = proxies.get(value)
  if (cached) return cached as T
  const proxy = new Proxy(value, {
    get(target, prop, receiver) {
      const found = Reflect.get(target, prop, receiver)
      if (typeof found === 'object' && found !== null) return wrap(found, notify, proxies)
      return found
    },
    set(target, prop, next, receiver) {
      const ok = Reflect.set(target, prop, next, receiver)
      notify()
      return ok
    },
    deleteProperty(target, prop) {
      const ok = Reflect.deleteProperty(target, prop)
      notify()
      return ok
    },
  })
  proxies.set(value, proxy)
  return proxy
}

export function state<T extends object>(initial: T): T & Store {
  const listeners = new Set<() => void>()
  let version = 0
  const store: Store = {
    subscribe(listener) {
      listeners.add(listener)
      return () => { listeners.delete(listener) }
    },
    snapshot() {
      return version
    },
  }
  const notify = () => {
    version += 1
    for (const listener of listeners) listener()
  }
  return wrap(Object.assign(initial, store), notify, new WeakMap()) as T & Store
}

export function useStore(store: Store) {
  return useSyncExternalStore(store.subscribe, store.snapshot, store.snapshot)
}
