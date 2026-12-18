interface LiveHostPayload {
  monitorId: string
  wallpaperId: string
  renderer: 'shader' | 'particles' | 'video' | 'sysmon' | 'audio' | 'plugin'
  preset: string
  mediaUrl?: string
  paused: boolean
  fps: number
  volume: number
  muted: boolean
  speed: number
  mouseInteractive: boolean
  cpuUsagePct: number
  memoryUsedMb: number
  memoryTotalMb: number
  blurPx?: number
  brightness?: number
  contrast?: number
  saturation?: number
  hueDeg?: number
  parallaxStrength?: number
  particleCount?: number
  overlayText?: string
  overlayOpacity?: number
  transition?: string
  transitionMs?: number
  netRxKbps?: number
  netTxKbps?: number
  renderScale?: number
}

const stageEl = document.getElementById('stage') as HTMLDivElement
const glCanvas = document.getElementById('gl-canvas') as HTMLCanvasElement
const fxCanvas = document.getElementById('fx-canvas') as HTMLCanvasElement
const videoEl = document.getElementById('video-layer') as HTMLVideoElement
const pluginFrame = document.getElementById('plugin-frame') as HTMLIFrameElement
const overlayTextEl = document.getElementById('overlay-text') as HTMLDivElement
const sysmonHud = document.getElementById('sysmon-hud') as HTMLDivElement
const hudCpu = document.getElementById('hud-cpu') as HTMLElement
const hudRam = document.getElementById('hud-ram') as HTMLElement
const hudNet = document.getElementById('hud-net') as HTMLElement

let state: LiveHostPayload = {
  monitorId: 'display-1',
  wallpaperId: 'obsidian-ridges',
  renderer: 'shader',
  preset: 'obsidian-aurora',
  paused: false,
  fps: 60,
  volume: 0,
  muted: true,
  speed: 1,
  mouseInteractive: true,
  cpuUsagePct: 0,
  memoryUsedMb: 0,
  memoryTotalMb: 0,
  blurPx: 0,
  brightness: 1,
  contrast: 1,
  saturation: 1,
  hueDeg: 0,
  parallaxStrength: 1,
  particleCount: 70,
  overlayText: '',
  overlayOpacity: 0.85,
  transition: 'fade',
  transitionMs: 450,
  netRxKbps: 0,
  netTxKbps: 0,
}

const pointer = { x: 0.5, y: 0.5 }
window.addEventListener('pointermove', (e) => {
  if (!state.mouseInteractive) return
  pointer.x = e.clientX / Math.max(1, window.innerWidth)
  pointer.y = 1 - e.clientY / Math.max(1, window.innerHeight)
  if (pluginFrame.style.display === 'block' && pluginFrame.contentWindow) {
    pluginFrame.contentWindow.postMessage(
      { type: 'vistara:pointer', x: pointer.x, y: pointer.y },
      '*'
    )
  }
})

// ---------- WebGL2 Fragment Shader Renderer ----------
const gl = glCanvas.getContext('webgl2', { antialias: false, powerPreference: 'low-power' })
let glProgram: WebGLProgram | null = null
let uTime: WebGLUniformLocation | null = null
let uRes: WebGLUniformLocation | null = null
let uMouse: WebGLUniformLocation | null = null
let uMode: WebGLUniformLocation | null = null

function initWebGL() {
  if (!gl) return
  const vsSrc = `#version 300 es
  in vec2 a_pos;
  void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }`

  const fsSrc = `#version 300 es
  precision highp float;
  uniform float u_time;
  uniform vec2 u_res;
  uniform vec2 u_mouse;
  uniform int u_mode;
  out vec4 outColor;

  float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
  }
  float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
      mix(hash(i + vec2(0.0, 0.0)), hash(i + vec2(1.0, 0.0)), u.x),
      mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
      u.y
    );
  }
  float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
      v += a * noise(p);
      p *= 2.02;
      a *= 0.5;
    }
    return v;
  }

  void main() {
    vec2 uv = gl_FragCoord.xy / u_res;
    vec2 m = (u_mouse - 0.5) * 0.16;
    float t = u_time * 0.16;

    vec2 q = vec2(fbm(uv * 2.4 + m + vec2(t * 0.4, -t * 0.2)),
                  fbm(uv * 2.4 - m + vec2(-t * 0.3, t * 0.35)));
    float f = fbm(uv * 2.8 + q + vec2(0.0, t * 0.25));

    vec3 c0 = vec3(0.045, 0.055, 0.082);
    vec3 c1 = vec3(0.11, 0.18, 0.26);
    vec3 c2 = vec3(0.24, 0.38, 0.49);
    if (u_mode == 1) {
      c1 = vec3(0.08, 0.22, 0.24);
      c2 = vec3(0.20, 0.45, 0.43);
    } else if (u_mode == 2) {
      c1 = vec3(0.13, 0.15, 0.22);
      c2 = vec3(0.32, 0.38, 0.52);
    }

    vec3 col = mix(c0, c1, smoothstep(0.18, 0.72, f));
    col = mix(col, c2, smoothstep(0.55, 0.95, q.x * f * 1.4));
    outColor = vec4(col, 1.0);
  }`

  const compile = (type: number, src: string) => {
    const s = gl.createShader(type)!
    gl.shaderSource(s, src)
    gl.compileShader(s)
    return s
  }

  glProgram = gl.createProgram()!
  gl.attachShader(glProgram, compile(gl.VERTEX_SHADER, vsSrc))
  gl.attachShader(glProgram, compile(gl.FRAGMENT_SHADER, fsSrc))
  gl.linkProgram(glProgram)
  gl.useProgram(glProgram)

  const buf = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, buf)
  gl.bufferData(
    gl.ARRAY_BUFFER,
    new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]),
    gl.STATIC_DRAW
  )
  const loc = gl.getAttribLocation(glProgram, 'a_pos')
  gl.enableVertexAttribArray(loc)
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0)

  uTime = gl.getUniformLocation(glProgram, 'u_time')
  uRes = gl.getUniformLocation(glProgram, 'u_res')
  uMouse = gl.getUniformLocation(glProgram, 'u_mouse')
  uMode = gl.getUniformLocation(glProgram, 'u_mode')
}

initWebGL()

// ---------- Particle / Audio-Reactive 2D Canvas ----------
const ctx = fxCanvas.getContext('2d')
let particles = makeParticles(70)

function makeParticles(count: number) {
  const safe = Math.max(10, Math.min(260, count))
  return Array.from({ length: safe }, () => ({
    x: Math.random(),
    y: Math.random(),
    vx: (Math.random() - 0.5) * 0.00045,
    vy: (Math.random() - 0.5) * 0.00045,
    r: Math.random() * 1.8 + 0.8,
  }))
}

function resizeAll() {
  const scale = Math.max(0.5, Math.min(1.5, state.renderScale ?? 1))
  const dpr = Math.min(window.devicePixelRatio || 1, 1.5) * scale
  const w = Math.max(320, Math.round(window.innerWidth * dpr))
  const h = Math.max(240, Math.round(window.innerHeight * dpr))
  glCanvas.width = w
  glCanvas.height = h
  fxCanvas.width = w
  fxCanvas.height = h
  if (gl) gl.viewport(0, 0, w, h)
}
window.addEventListener('resize', resizeAll)
resizeAll()

let lastWallpaperId = state.wallpaperId

function applyVisualFilters() {
  const blur = state.blurPx ?? 0
  const bright = state.brightness ?? 1
  const contrast = state.contrast ?? 1
  const sat = state.saturation ?? 1
  const hue = state.hueDeg ?? 0
  stageEl.style.filter = `blur(${blur}px) brightness(${bright}) contrast(${contrast}) saturate(${sat}) hue-rotate(${hue}deg)`

  if (state.overlayText && state.overlayText.trim()) {
    overlayTextEl.textContent = state.overlayText
    overlayTextEl.style.opacity = String(state.overlayOpacity ?? 0.85)
    overlayTextEl.style.display = 'block'
  } else {
    overlayTextEl.style.display = 'none'
  }
}

function syncLayerVisibility() {
  if (state.wallpaperId !== lastWallpaperId && state.transition !== 'instant') {
    const dur = Math.max(120, Math.min(2500, state.transitionMs ?? 450))
    stageEl.style.transition = `opacity ${dur}ms cubic-bezier(0.16, 1, 0.3, 1), filter 180ms ease`
    stageEl.style.opacity = '0.25'
    window.setTimeout(() => {
      stageEl.style.opacity = '1'
    }, 40)
  }
  lastWallpaperId = state.wallpaperId

  const targetCount = state.particleCount ?? 70
  if (Math.abs(particles.length - targetCount) > 4) {
    particles = makeParticles(targetCount)
  }

  const isVideo = state.renderer === 'video' && Boolean(state.mediaUrl)
  const isPlugin = state.renderer === 'plugin' && Boolean(state.mediaUrl)
  const isFx = state.renderer === 'particles' || state.renderer === 'audio'
  const isSysmon = state.renderer === 'sysmon'

  glCanvas.style.display = isVideo || isPlugin ? 'none' : 'block'
  fxCanvas.style.display = isFx ? 'block' : 'none'
  videoEl.style.display = isVideo ? 'block' : 'none'
  pluginFrame.style.display = isPlugin ? 'block' : 'none'
  sysmonHud.style.display = isSysmon ? 'block' : 'none'

  if (isPlugin && state.mediaUrl && pluginFrame.src !== state.mediaUrl) {
    pluginFrame.src = state.mediaUrl
  }

  if (isVideo && state.mediaUrl && videoEl.src !== state.mediaUrl) {
    videoEl.src = state.mediaUrl
  }
  videoEl.muted = state.muted
  videoEl.volume = state.volume
  videoEl.playbackRate = state.speed
  if (isVideo) {
    if (state.paused) videoEl.pause()
    else void videoEl.play().catch(() => {})
  } else {
    videoEl.pause()
  }

  applyVisualFilters()
  hudCpu.textContent = `${state.cpuUsagePct.toFixed(1)}%`
  hudRam.textContent = `${state.memoryUsedMb} / ${state.memoryTotalMb} MB`
  hudNet.textContent = `${(state.netRxKbps ?? 0).toFixed(0)} ↓ / ${(state.netTxKbps ?? 0).toFixed(0)} ↑ KB/s`
}

let lastFrame = 0
let simTime = 0

function tick(now: number) {
  requestAnimationFrame(tick)
  if (state.paused) {
    lastFrame = now
    return
  }

  const minDelta = 1000 / Math.max(15, state.fps)
  if (now - lastFrame < minDelta) return
  const dt = Math.min(0.1, (now - (lastFrame || now)) / 1000) * state.speed
  lastFrame = now
  simTime += dt

  const parallax = state.parallaxStrength ?? 1
  const mx = 0.5 + (pointer.x - 0.5) * parallax
  const my = 0.5 + (pointer.y - 0.5) * parallax

  if (gl && glProgram && glCanvas.style.display !== 'none') {
    gl.useProgram(glProgram)
    gl.uniform1f(uTime, simTime)
    gl.uniform2f(uRes, glCanvas.width, glCanvas.height)
    gl.uniform2f(uMouse, mx, my)
    const mode = state.preset === 'liquid-horizon' ? 1 : state.preset === 'fluid-silk' ? 2 : 0
    gl.uniform1i(uMode, mode)
    gl.drawArrays(gl.TRIANGLES, 0, 6)
  }

  if (ctx && fxCanvas.style.display !== 'none') {
    const w = fxCanvas.width
    const h = fxCanvas.height
    ctx.clearRect(0, 0, w, h)

    if (state.renderer === 'audio') {
      const bars = 48
      const barW = (w * 0.6) / bars
      const startX = w * 0.2
      for (let i = 0; i < bars; i++) {
        const amp = (Math.sin(simTime * 3.1 + i * 0.45) * 0.5 + 0.5) * 0.7 + 0.15
        const bh = amp * h * 0.24
        ctx.fillStyle = 'rgba(205, 224, 245, 0.36)'
        ctx.fillRect(startX + i * barW, h * 0.72 - bh, barW * 0.68, bh)
      }
    } else {
      for (const p of particles) {
        p.x = (p.x + p.vx + 1) % 1
        p.y = (p.y + p.vy + 1) % 1
        const px = p.x * w + (mx - 0.5) * 28
        const py = p.y * h + (0.5 - my) * 28
        ctx.fillStyle = 'rgba(225, 235, 248, 0.55)'
        ctx.beginPath()
        ctx.arc(px, py, p.r, 0, Math.PI * 2)
        ctx.fill()
      }
    }
  }
}

requestAnimationFrame(tick)
syncLayerVisibility()

async function attachTauriListeners() {
  if (!('__TAURI_INTERNALS__' in window)) return
  try {
    const [{ listen }, { invoke }] = await Promise.all([
      import('@tauri-apps/api/event'),
      import('@tauri-apps/api/core'),
    ])
    const params = new URLSearchParams(window.location.search)
    const monitorId = params.get('monitor') || 'display-1'
    const initial = await invoke<LiveHostPayload | null>('get_live_host_payload', { monitorId })
    if (initial) {
      state = { ...state, ...initial }
      resizeAll()
      syncLayerVisibility()
    }
    await listen<LiveHostPayload>('live://update', (event) => {
      const prevScale = state.renderScale
      state = { ...state, ...event.payload }
      if (state.renderScale !== prevScale) resizeAll()
      syncLayerVisibility()
    })
    await listen<{
      cpuUsagePct: number
      memoryUsedMb: number
      memoryTotalMb: number
      netRxKbps?: number
      netTxKbps?: number
    }>('system://metrics', (event) => {
      state.cpuUsagePct = event.payload.cpuUsagePct
      state.memoryUsedMb = event.payload.memoryUsedMb
      state.memoryTotalMb = event.payload.memoryTotalMb
      state.netRxKbps = event.payload.netRxKbps ?? 0
      state.netTxKbps = event.payload.netTxKbps ?? 0
      if (state.renderer === 'sysmon') {
        hudCpu.textContent = `${state.cpuUsagePct.toFixed(1)}%`
        hudRam.textContent = `${state.memoryUsedMb} / ${state.memoryTotalMb} MB`
        hudNet.textContent = `${state.netRxKbps.toFixed(0)} ↓ / ${state.netTxKbps.toFixed(0)} ↑ KB/s`
      }
      if (pluginFrame.style.display === 'block' && pluginFrame.contentWindow) {
        pluginFrame.contentWindow.postMessage(
          { type: 'vistara:metrics', metrics: event.payload },
          '*'
        )
      }
    })
  } catch {
    // Standalone browser preview
  }
}
void attachTauriListeners()
