<!-- Based on thinking-orbs (MIT), Copyright (c) 2026 Jakub Antalik / Libraries.dev. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { prefersReducedMotion } from 'svelte/motion'

  let {
    state = 'searching',
    dark = true,
  }: { state?: 'searching' | 'working'; dark?: boolean } = $props()

  const SIZE = 64
  let canvas: HTMLCanvasElement

  interface Dot {
    x: number
    y: number
    z: number
    r: number
    white: number
    a?: number
  }

  const rs = (SIZE / 300) ** 0.6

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

  /// globe: a scan meridian sweeps a dotted sphere — the "searching" state.
  function globe(t: number): Dot[] {
    const radius = (SIZE / 2) * 0.82
    const pt = makeProj(t * 0.5, 0.4 + 0.06 * Math.sin(t * 0.35), SIZE / 2, SIZE / 2, radius)
    const scan = t * (0.5 + (1.7 - 0.5) * 4.08)
    const dots: Dot[] = []
    for (let li = 0; li <= 11; li++) {
      const lat = -Math.PI / 2 + (li / 11) * Math.PI
      const cosLat = Math.cos(lat)
      const sinLat = Math.sin(lat)
      const count = Math.max(1, Math.round(Math.abs(cosLat) * 29))
      for (let lj = 0; lj < count; lj++) {
        const lon = (lj / count) * 2 * Math.PI
        const [x, y, z] = pt(cosLat * Math.cos(lon), sinLat, cosLat * Math.sin(lon))
        const depth = (z + 1) / 2
        const d = angleDelta(lon + t * 0.5, scan)
        const boost = Math.exp(-(d * d) / 0.18) * Math.max(0, z)
        dots.push({
          x, y, z,
          r: (0.69 + 1.955 * depth + 1.15 * boost) * rs,
          white: 0.62 - 0.54 * depth,
          a: 0.45 + 0.55 * Math.min(1, boost),
        })
      }
    }
    return dots
  }

  /// orbits: particles run on tilted ghost paths — the "working" state.
  function orbits(t: number): Dot[] {
    const R = (SIZE / 2) * 0.82
    const pt = makeProj(t * 0.12, 0.3, SIZE / 2, SIZE / 2, 1)
    const dots: Dot[] = []
    for (let orb = 0; orb < 12; orb++) {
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
      const vx = ny * 0 - nz * uy
      const vy = nz * ux - nx * 0
      const vz = nx * uy - ny * ux
      const speed = (0.25 + 0.55 * h3) * (h3 > 0.5 ? 1 : -1)

      const point = (a: number): [number, number, number] => {
        const c = Math.cos(a)
        const s = Math.sin(a)
        return pt((ux * c + vx * s) * ro, (uy * c + vy * s) * ro, (vz * s) * ro)
      }
      for (let k = 0; k < 40; k++) {
        const [x, y, z] = point((k / 40) * 2 * Math.PI)
        const depth = (z / ro + 1) / 2
        dots.push({
          x, y, z,
          r: 0.9 * rs,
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
          r: (1.2 + 1.6 * depth) * rs,
          white: 0.3 - 0.22 * depth,
        })
      }
    }
    return dots
  }

  onMount(() => {
    const dpr = window.devicePixelRatio || 1
    canvas.width = SIZE * dpr
    canvas.height = SIZE * dpr
    const ctx = canvas.getContext('2d')!
    ctx.scale(dpr, dpr)
    let frame = 0
    const start = performance.now()

    const draw = (now: number) => {
      ctx.clearRect(0, 0, SIZE, SIZE)
      const t = ((now - start) / 1000) * (state === 'searching' ? 2.015 : 1.885)
      const dots = (state === 'searching' ? globe(t) : orbits(t)).sort((a, b) => a.z - b.z)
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

<span class="orb">
  <canvas bind:this={canvas} width={SIZE} height={SIZE} aria-hidden="true"></canvas>
  <span class="label">{state === 'searching' ? 'Searching sources' : 'Thinking'}</span>
</span>

<style>
  .orb {
    display: inline-block;
    width: 64px;
    height: 64px;
  }
  canvas {
    display: block;
    width: 64px;
    height: 64px;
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
