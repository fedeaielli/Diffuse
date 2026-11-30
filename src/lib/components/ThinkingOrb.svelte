<!-- Based on thinking-orbs (MIT), Copyright (c) 2026 Jakub Antalik / Libraries.dev. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { prefersReducedMotion } from 'svelte/motion'

  let {
    phase = 'thinking',
    size = 64,
    dark = true,
  }: {
    phase?: 'thinking' | 'searching' | 'processing' | 'writing'
    size?: 20 | 64
    dark?: boolean
  } = $props()

  let canvas: HTMLCanvasElement

  interface Dot {
    x: number
    y: number
    z: number
    r: number
    white: number
    a?: number
  }

  function hashD(a: number, b: number): number {
    const h = Math.sin(a * 12.9898 + b * 78.233) * 43758.5453
    return h - Math.floor(h)
  }

  function angleDelta(a: number, b: number): number {
    return Math.atan2(Math.sin(a - b), Math.cos(a - b))
  }

  function makeProj(yaw: number, tilt: number, cx: number, cy: number, scale: number) {
    const st = Math.sin(tilt)
    const ct = Math.cos(tilt)
    const sy = Math.sin(yaw)
    const cyw = Math.cos(yaw)
    return (x: number, y: number, z: number): [number, number, number] => {
      const x1 = x * cyw + z * sy
      const z1 = -x * sy + z * cyw
      const y1 = y * ct - z1 * st
      const z2 = y * st + z1 * ct
      return [cx + x1 * scale, cy - y1 * scale, z2]
    }
  }

  /// globe: a scan meridian sweeps a dotted sphere — "searching".
  function globe(t: number, rs: number): Dot[] {
    const small = size === 20
    const rings = small ? 6 : 11
    const density = small ? 14 : 29
    const rBase = small ? 1.05 : 0.69
    const rDepth = small ? 2.975 : 1.955
    const rBoost = small ? 1.75 : 1.15
    const scanMul = small ? 4.335 : 4.08
    const dimBase = small ? 0.45 : 0.45
    const radius = (size / 2) * 0.82
    const pt = makeProj(t * 0.5, 0.4 + 0.06 * Math.sin(t * 0.35), size / 2, size / 2, radius)
    const scan = t * (0.5 + (1.7 - 0.5) * scanMul)
    const dots: Dot[] = []
    for (let li = 0; li <= rings; li++) {
      const lat = -Math.PI / 2 + (li / rings) * Math.PI
      const cosLat = Math.cos(lat)
      const sinLat = Math.sin(lat)
      const count = Math.max(1, Math.round(Math.abs(cosLat) * density))
      for (let lj = 0; lj < count; lj++) {
        const lon = (lj / count) * 2 * Math.PI
        const [x, y, z] = pt(cosLat * Math.cos(lon), sinLat, cosLat * Math.sin(lon))
        const depth = (z + 1) / 2
        const d = angleDelta(lon + t * 0.5, scan)
        const boost = Math.exp(-(d * d) / 0.18) * Math.max(0, z)
        dots.push({
          x, y, z,
          r: (rBase + rDepth * depth + rBoost * boost) * rs,
          white: 0.62 - 0.54 * depth,
          a: dimBase + (1 - dimBase) * Math.min(1, boost),
        })
      }
    }
    return dots
  }

  /// orbits: particles run on tilted ghost paths — "thinking"/"processing".
  function orbits(t: number, rs: number): Dot[] {
    const small = size === 20
    const orbitN = small ? 3 : 12
    const ghostN = small ? 10 : 40
    const ghostR = (small ? 2.16 : 0.9) * rs
    const partR = (small ? 2.88 : 1.2) * rs
    const partRDepth = (small ? 3.84 : 1.6) * rs
    const R = (size / 2) * 0.82
    const pt = makeProj(t * 0.12, 0.3, size / 2, size / 2, 1)
    const dots: Dot[] = []
    for (let orb = 0; orb < orbitN; orb++) {
      const h1 = hashD(orb, 1.7)
      const h2 = hashD(orb, 5.2)
      const h3 = hashD(orb, 8.9)
      const ro = R * (0.45 + 0.52 * h1)
      const th = h1 * 2 * Math.PI
      const phi = Math.acos(2 * h2 - 1)
      const nx = Math.sin(phi) * Math.cos(th)
      const ny = Math.cos(phi)
      const nz = Math.sin(phi) * Math.sin(th)
      let ux = -ny
      let uy = nx
      const ul = Math.max(1e-6, Math.sqrt(ux * ux + uy * uy))
      ux /= ul
      uy /= ul
      const vx = -nz * uy
      const vy = nz * ux
      const vz = nx * uy - ny * ux
      const speed = (0.25 + 0.55 * h3) * (h3 > 0.5 ? 1 : -1)

      const point = (a: number): [number, number, number] => {
        const c = Math.cos(a)
        const s = Math.sin(a)
        return pt((ux * c + vx * s) * ro, (uy * c + vy * s) * ro, vz * s * ro)
      }
      for (let k = 0; k < ghostN; k++) {
        const [x, y, z] = point((k / ghostN) * 2 * Math.PI)
        const depth = (z / ro + 1) / 2
        dots.push({
          x, y, z,
          r: ghostR,
          white: 0.72,
          a: 0.5 * (0.4 + 0.6 * depth),
        })
      }
      for (let m = 0; m < 3; m++) {
        const a = t * speed + (m / 3) * 2 * Math.PI + h2 * 6
        const [x, y, z] = point(a)
        const depth = (z / ro + 1) / 2
        dots.push({
          x, y, z,
          r: partR + partRDepth * depth,
          white: 0.3 - 0.22 * depth,
        })
      }
    }
    return dots
  }

  onMount(() => {
    const dpr = window.devicePixelRatio || 1
    canvas.width = size * dpr
    canvas.height = size * dpr
    const ctx = canvas.getContext('2d')!
    ctx.scale(dpr, dpr)
    let frame = 0
    const start = performance.now()

    const draw = (now: number) => {
      const rs = (size / 300) ** 0.6
      const speed = phase === 'searching' ? (size === 20 ? 2.665 : 2.015) : (size === 20 ? 3.9 : 1.885)
      const t = ((now - start) / 1000) * speed
      ctx.clearRect(0, 0, size, size)
      const dots = (phase === 'searching' ? globe(t, rs) : orbits(t, rs)).sort((a, b) => a.z - b.z)
      for (const dot of dots) {
        const w = Math.min(1, Math.max(0, dot.white))
        const g = Math.round((dark ? 1 - w : w) * 255)
        ctx.fillStyle = `rgba(${g},${g},${g},${dot.a ?? 1})`
        ctx.beginPath()
        ctx.arc(dot.x, dot.y, Math.max(0.3, dot.r), 0, Math.PI * 2)
        ctx.fill()
      }
      frame = prefersReducedMotion.current ? 0 : requestAnimationFrame(draw)
    }

    draw(start)
    return () => cancelAnimationFrame(frame)
  })
</script>

<span class="orb" style:width="{size}px" style:height="{size}px">
  <canvas bind:this={canvas} width={size} height={size} aria-hidden="true"></canvas>
  <span class="label">{phase === 'searching' ? 'Searching sources' : phase === 'processing' ? 'Processing' : 'Thinking'}</span>
</span>

<style>
  .orb {
    display: inline-block;
    flex: 0 0 auto;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
  .label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
