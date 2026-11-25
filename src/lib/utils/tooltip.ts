type TipAction = { update: (text: string) => void; destroy: () => void }

let node: HTMLDivElement | undefined

export function tip(el: HTMLElement, text: string): TipAction {
  const show = (value: string) => {
    if (!value) return
    node ??= document.createElement('div')
    node.className = 'gitpad-tip'
    node.textContent = value
    document.body.appendChild(node)
    const box = el.getBoundingClientRect()
    node.style.left = `${Math.min(box.left, window.innerWidth - node.offsetWidth - 8)}px`
    node.style.top = `${Math.max(4, box.top - node.offsetHeight - 6)}px`
  }
  const hide = () => {
    node?.remove()
    node = undefined
  }
  const enter = () => show(text)
  el.addEventListener('mouseenter', enter)
  el.addEventListener('focus', enter)
  el.addEventListener('mouseleave', hide)
  el.addEventListener('blur', hide)
  return {
    update(next: string) {
      text = next
    },
    destroy() {
      hide()
      el.removeEventListener('mouseenter', enter)
      el.removeEventListener('focus', enter)
      el.removeEventListener('mouseleave', hide)
      el.removeEventListener('blur', hide)
    },
  }
}
