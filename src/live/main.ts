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
  fitMode?: 'fill' | 'fit' | 'stretch' | 'center' | 'span'
  targetWidth?: number | null
  targetHeight?: number | null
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
  renderScale: 0.85,
  fitMode: 'fill',
}

let convertFileSrcFn: ((filePath: string) => string) | null = null
let invokeFn: (<T>(cmd: string, args?: Record<string, unknown>) => Promise<T>) | null = null
let measuredFps = 0
let fpsCounter = 0
let fpsWindowStart = 0
let videoPlaybackState = 'idle'
let lastVideoError: string | null = null

function reportHostDiagnostics(applyStatus = 'active', errorOverride?: string | null) {
  if (!invokeFn) return
  const isVideo = state.renderer === 'video' && Boolean(state.mediaUrl)
  const actualW = isVideo
    ? videoEl.videoWidth || Math.round(window.innerWidth)
    : isGlActive()
      ? glCanvas.width
      : Math.round(window.innerWidth)
  const actualH = isVideo
    ? videoEl.videoHeight || Math.round(window.innerHeight)
    : isGlActive()
      ? glCanvas.height
      : Math.round(window.innerHeight)

  const report = {
    monitorId: state.monitorId,
    wallpaperId: state.wallpaperId,
    applyStatus,
    hwnd: null,
    attached: true,
    requestedWidth: state.targetWidth ?? Math.round(window.innerWidth),
    requestedHeight: state.targetHeight ?? Math.round(window.innerHeight),
    actualWidth: actualW,
    actualHeight: actualH,
    requestedFps: state.fps,
    actualFps: state.paused
      ? 0
      : isVideo
        ? videoPlaybackState === 'playing'
          ? state.fps
          : 0
        : Number(measuredFps.toFixed(1)),
    renderer: state.renderer,
    videoState: isVideo ? videoPlaybackState : 'n/a',
    lastError: errorOverride ?? lastVideoError,
    updatedAt: Math.floor(Date.now() / 1000),
  }
  void invokeFn('report_live_host_diagnostics', { report }).catch(() => {})
}

function resolveLiveMediaUrl(raw?: string): string | undefined {
  if (!raw) return undefined
  if (
    raw.startsWith('http://') ||
    raw.startsWith('https://') ||
    raw.startsWith('asset:') ||
    raw.startsWith('blob:') ||
    raw.startsWith('data:')
  ) {
    return raw
  }
  return convertFileSrcFn ? convertFileSrcFn(raw) : raw
}

function mapObjectFit(fitMode?: LiveHostPayload['fitMode']): string {
  switch (fitMode) {
    case 'fit':
      return 'contain'
    case 'stretch':
      return 'fill'
    case 'center':
      return 'none'
    case 'fill':
    case 'span':
    default:
      return 'cover'
  }
}

const pointer = { x: 0.5, y: 0.5 }
window.addEventListener(
  'pointermove',
  (e) => {
    if (state.paused || document.hidden || !state.mouseInteractive) return
    pointer.x = e.clientX / Math.max(1, window.innerWidth)
    pointer.y = 1 - e.clientY / Math.max(1, window.innerHeight)
    if (pluginFrame.style.display === 'block' && pluginFrame.contentWindow) {
      pluginFrame.contentWindow.postMessage(
        { type: 'vistara:pointer', x: pointer.x, y: pointer.y },
        '*'
      )
    }
  },
  { passive: true }
)

// ---------- WebGL2 Fragment Shader Renderer (Lazy-initialized) ----------
let gl: WebGL2RenderingContext | null = null
let glInitialized = false
let glProgram: WebGLProgram | null = null
let uTime: WebGLUniformLocation | null = null
let uRes: WebGLUniformLocation | null = null
let uMouse: WebGLUniformLocation | null = null
let uMode: WebGLUniformLocation | null = null

function ensureWebGL() {
  if (glInitialized) return
  glInitialized = true
  gl = glCanvas.getContext('webgl2', {
    antialias: false,
    alpha: false,
    depth: false,
    stencil: false,
    preserveDrawingBuffer: false,
    powerPreference: 'low-power',
  })
  if (!gl) return
  const vsSrc = `#version 300 es
  in vec2 a_pos;
  void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }`

  // Fast polynomial-hash 3-octave domain-warped FBM (~3-4x lower GPU ALU than sin-based 12-octave FBM)
  const fsSrc = `#version 300 es
  precision mediump float;
  uniform float u_time;
  uniform vec2 u_res;
  uniform vec2 u_mouse;
  uniform int u_mode;
  out vec4 outColor;

  float hash(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
  }
  float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(
      mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
      mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
      u.y
    );
  }
  float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.55;
    for (int i = 0; i < 3; i++) {
      v += a * noise(p);
      p = p * 2.03 + vec2(1.7, 9.2);
      a *= 0.45;
    }
    return v;
  }

  void main() {
    vec2 uv = gl_FragCoord.xy / u_res;
    vec2 m = (u_mouse - 0.5) * 0.16;
    float t = u_time * 0.16;

    vec2 q = vec2(fbm(uv * 2.3 + m + vec2(t * 0.4, -t * 0.2)),
                  fbm(uv * 2.3 - m + vec2(-t * 0.3, t * 0.35)));
    float f = fbm(uv * 2.7 + q + vec2(0.0, t * 0.25));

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
    const s = gl!.createShader(type)!
    gl!.shaderSource(s, src)
    gl!.compileShader(s)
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

// ---------- Particle / Audio-Reactive 2D Canvas ----------
const ctx = fxCanvas.getContext('2d')
let particles = makeParticles(70)

function makeParticles(count: number) {
  const safe = Math.max(10, Math.min(240, count))
  return Array.from({ length: safe }, () => ({
    x: Math.random(),
    y: Math.random(),
    vx: (Math.random() - 0.5) * 0.00045,
    vy: (Math.random() - 0.5) * 0.00045,
    r: Math.random() * 1.8 + 0.8,
  }))
}

function isGlActive() {
  const isVideo = state.renderer === 'video' && Boolean(state.mediaUrl)
  const isPlugin = state.renderer === 'plugin' && Boolean(state.mediaUrl)
  return !isVideo && !isPlugin
}

function isFxActive() {
  return state.renderer === 'particles' || state.renderer === 'audio'
}

function resizeAll() {
  const scale = Math.max(0.5, Math.min(1.0, state.renderScale ?? 0.85))
  const vw = Math.max(320, window.innerWidth)
  const vh = Math.max(240, window.innerHeight)

  if (isGlActive()) {
    ensureWebGL()
    // Cap procedural FBM shader buffer: respect explicit Custom targetWidth/Height or profile-scaled cap (640/960/1280)
    const profileCap = scale <= 0.65 ? 640 : scale <= 0.85 ? 960 : 1280
    const targetW =
      state.targetWidth && state.targetWidth > 0
        ? Math.min(vw, Math.max(320, Math.round(state.targetWidth * scale)))
        : Math.min(vw, profileCap)
    const ratio = targetW / vw
    const gw = Math.max(320, Math.round(targetW))
    const gh =
      state.targetHeight && state.targetHeight > 0
        ? Math.min(vh, Math.max(200, Math.round(state.targetHeight * scale)))
        : Math.max(200, Math.round(vh * ratio))
    if (glCanvas.width !== gw || glCanvas.height !== gh) {
      glCanvas.width = gw
      glCanvas.height = gh
    }
    if (gl) gl.viewport(0, 0, gw, gh)
  } else if (glCanvas.width !== 1 || glCanvas.height !== 1) {
    glCanvas.width = 1
    glCanvas.height = 1
  }

  if (isFxActive()) {
    const fw = Math.max(320, Math.round(vw * scale))
    const fh = Math.max(200, Math.round(vh * scale))
    if (fxCanvas.width !== fw || fxCanvas.height !== fh) {
      fxCanvas.width = fw
      fxCanvas.height = fh
    }
  } else if (fxCanvas.width !== 1 || fxCanvas.height !== 1) {
    fxCanvas.width = 1
    fxCanvas.height = 1
  }
}
window.addEventListener('resize', resizeAll)

let lastWallpaperId = state.wallpaperId

function applyVisualFilters() {
  const blur = state.blurPx ?? 0
  const bright = state.brightness ?? 1
  const contrast = state.contrast ?? 1
  const sat = state.saturation ?? 1
  const hue = state.hueDeg ?? 0

  // Avoid allocating a full-screen Skia filter FBO when all adjustments are at identity
  const hasFilter =
    blur > 0.05 ||
    Math.abs(bright - 1) > 0.01 ||
    Math.abs(contrast - 1) > 0.01 ||
    Math.abs(sat - 1) > 0.01 ||
    Math.abs(hue) > 0

  stageEl.style.filter = hasFilter
    ? `blur(${blur}px) brightness(${bright}) contrast(${contrast}) saturate(${sat}) hue-rotate(${hue}deg)`
    : 'none'

  if (state.overlayText && state.overlayText.trim()) {
    overlayTextEl.textContent = state.overlayText
    overlayTextEl.style.opacity = String(state.overlayOpacity ?? 0.85)
    overlayTextEl.style.display = 'block'
  } else {
    overlayTextEl.style.display = 'none'
  }
}

let rafId: number | null = null
let timerId: number | null = null
let lastFrame = 0
let simTime = 0

function needsAnimationLoop(): boolean {
  if (state.paused || document.hidden) return false
  const isVideo = state.renderer === 'video' && Boolean(state.mediaUrl)
  const isPlugin = state.renderer === 'plugin' && Boolean(state.mediaUrl)
  return !isVideo && !isPlugin
}

function stopLoop() {
  if (rafId !== null) {
    cancelAnimationFrame(rafId)
    rafId = null
  }
  if (timerId !== null) {
    window.clearTimeout(timerId)
    timerId = null
  }
}

function scheduleNextFrame() {
  if (!needsAnimationLoop()) return
  const fps = Math.max(15, state.fps)
  if (fps <= 30) {
    const interval = Math.round(1000 / fps)
    timerId = window.setTimeout(() => {
      timerId = null
      rafId = requestAnimationFrame(tick)
    }, interval)
  } else {
    rafId = requestAnimationFrame(tick)
  }
}

function startLoop() {
  if (rafId === null && timerId === null && needsAnimationLoop()) {
    lastFrame = 0
    rafId = requestAnimationFrame(tick)
  }
}

function syncLayerVisibility() {
  if (state.wallpaperId !== lastWallpaperId && state.transition !== 'instant') {
    const dur = Math.max(120, Math.min(2500, state.transitionMs ?? 450))
    stageEl.style.transition = `opacity ${dur}ms cubic-bezier(0.16, 1, 0.3, 1)`
    stageEl.style.opacity = '0.25'
    window.setTimeout(() => {
      stageEl.style.opacity = '1'
      window.setTimeout(() => {
        stageEl.style.transition = ''
      }, dur + 30)
    }, 40)
  }
  lastWallpaperId = state.wallpaperId

  const targetCount = state.particleCount ?? 70
  if (Math.abs(particles.length - targetCount) > 4) {
    particles = makeParticles(targetCount)
  }

  const isVideo = state.renderer === 'video' && Boolean(state.mediaUrl)
  const isPlugin = state.renderer === 'plugin' && Boolean(state.mediaUrl)
  const isFx = isFxActive()
  const isSysmon = state.renderer === 'sysmon'

  glCanvas.style.display = isVideo || isPlugin ? 'none' : 'block'
  fxCanvas.style.display = isFx ? 'block' : 'none'
  videoEl.style.display = isVideo ? 'block' : 'none'
  pluginFrame.style.display = isPlugin ? 'block' : 'none'
  sysmonHud.style.display = isSysmon ? 'block' : 'none'

  resizeAll()

  const resolvedMediaUrl = resolveLiveMediaUrl(state.mediaUrl)

  if (isPlugin && resolvedMediaUrl) {
    if (pluginFrame.src !== resolvedMediaUrl) {
      pluginFrame.src = resolvedMediaUrl
    }
  } else if (pluginFrame.src && pluginFrame.src !== 'about:blank') {
    pluginFrame.src = 'about:blank'
  }

  if (isVideo && resolvedMediaUrl) {
    lastVideoError = null
    if (videoEl.src !== resolvedMediaUrl) {
      videoPlaybackState = 'loading'
      videoEl.src = resolvedMediaUrl
    }
    videoEl.style.objectFit = mapObjectFit(state.fitMode)
    videoEl.muted = state.muted
    videoEl.volume = state.volume
    videoEl.playbackRate = state.speed
    if (state.paused || document.hidden) {
      videoPlaybackState = 'paused'
      videoEl.pause()
    } else {
      void videoEl.play().catch(() => {
        if (!videoEl.muted) {
          videoEl.muted = true
          void videoEl.play().catch(() => {})
        }
      })
    }
  } else if (videoEl.hasAttribute('src')) {
    videoPlaybackState = 'idle'
    lastVideoError = null
    videoEl.pause()
    videoEl.removeAttribute('src')
    videoEl.load()
  }

  applyVisualFilters()
  hudCpu.textContent = `${state.cpuUsagePct.toFixed(1)}%`
  hudRam.textContent = `${state.memoryUsedMb} / ${state.memoryTotalMb} MB`
  hudNet.textContent = `${(state.netRxKbps ?? 0).toFixed(0)} ↓ / ${(state.netTxKbps ?? 0).toFixed(0)} ↑ KB/s`

  if (needsAnimationLoop()) {
    stopLoop()
    startLoop()
  } else {
    stopLoop()
  }
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    stopLoop()
    if (!videoEl.paused) videoEl.pause()
  } else {
    syncLayerVisibility()
  }
})

function tick(now: number) {
  rafId = null
  if (!needsAnimationLoop()) {
    lastFrame = 0
    return
  }
  scheduleNextFrame()

  const minDelta = 1000 / Math.max(15, state.fps)
  if (state.fps > 30 && lastFrame > 0 && now - lastFrame < minDelta) return
  const dt = Math.min(0.1, (now - (lastFrame || now)) / 1000) * state.speed
  lastFrame = now
  simTime += dt

  if (fpsWindowStart === 0) fpsWindowStart = now
  fpsCounter += 1
  if (now - fpsWindowStart >= 1000) {
    measuredFps = (fpsCounter * 1000) / (now - fpsWindowStart)
    fpsCounter = 0
    fpsWindowStart = now
  }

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
      ctx.fillStyle = 'rgba(205, 224, 245, 0.36)'
      for (let i = 0; i < bars; i++) {
        const amp = (Math.sin(simTime * 3.1 + i * 0.45) * 0.5 + 0.5) * 0.7 + 0.15
        const bh = amp * h * 0.24
        ctx.fillRect(startX + i * barW, h * 0.72 - bh, barW * 0.68, bh)
      }
    } else {
      ctx.fillStyle = 'rgba(225, 235, 248, 0.55)'
      for (const p of particles) {
        p.x = (p.x + p.vx + 1) % 1
        p.y = (p.y + p.vy + 1) % 1
        const px = p.x * w + (mx - 0.5) * 28
        const py = p.y * h + (0.5 - my) * 28
        ctx.beginPath()
        ctx.arc(px, py, p.r, 0, Math.PI * 2)
        ctx.fill()
      }
    }
  }
}

videoEl.addEventListener('loadedmetadata', () => {
  videoPlaybackState = state.paused ? 'paused' : 'ready'
  reportHostDiagnostics('ready')
})
videoEl.addEventListener('playing', () => {
  videoPlaybackState = 'playing'
  lastVideoError = null
  reportHostDiagnostics('playing')
})
videoEl.addEventListener('pause', () => {
  if (videoEl.hasAttribute('src')) {
    videoPlaybackState = 'paused'
    reportHostDiagnostics('paused')
  }
})
videoEl.addEventListener('error', () => {
  const msg = videoEl.error?.message || 'Video decode or asset load failed'
  videoPlaybackState = 'error'
  lastVideoError = msg
  console.error('[vistara-live] video playback error', msg)
  reportHostDiagnostics('error', msg)
})

syncLayerVisibility()

async function attachTauriListeners() {
  if (!('__TAURI_INTERNALS__' in window)) return
  try {
    const [{ listen }, { invoke, convertFileSrc }] = await Promise.all([
      import('@tauri-apps/api/event'),
      import('@tauri-apps/api/core'),
    ])
    convertFileSrcFn = convertFileSrc
    invokeFn = invoke
    const params = new URLSearchParams(window.location.search)
    const monitorId = params.get('monitor') || 'display-1'
    const initial = await invoke<LiveHostPayload | null>('get_live_host_payload', { monitorId })
    if (initial) {
      state = { ...state, ...initial }
      syncLayerVisibility()
      reportHostDiagnostics('initialized')
    }
    await listen<LiveHostPayload>('live://update', (event) => {
      state = { ...state, ...event.payload }
      syncLayerVisibility()
      reportHostDiagnostics('updated')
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
