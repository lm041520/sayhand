// Multi-profile configuration store with DPAPI secret encryption and seamless legacy migration.
const fs = require('node:fs')
const { safeStorage } = require('electron')
const { PRESETS, PROTOCOLS, makeDefaultProfiles, protocolToApi } = require('./presets')

const encrypt = s => (s ? safeStorage.encryptString(s).toString('base64') : '')
const decrypt = s => (s ? safeStorage.decryptString(Buffer.from(s, 'base64')) : '')

function defaults() {
  return {
    version: 2,
    activeProfileId: 'deepseek-official',
    profiles: makeDefaultProfiles(),
    policy: 'auto,none,high,1,1',
    pause: 500,
    gate: 0,
    mic: '',
    top: true,
    showProcess: true,
  }
}

function load(file) {
  let raw = {}
  try {
    raw = JSON.parse(fs.readFileSync(file, 'utf8'))
  } catch {}
  const cfg = { ...defaults(), ...raw }
  // Ensure built-in presets exist and migrate v1 `brain` / `model` cleanly.
  if (!Array.isArray(cfg.profiles) || cfg.profiles.length === 0) {
    cfg.profiles = makeDefaultProfiles()
  } else {
    const existingIds = new Set(cfg.profiles.map(p => p.id))
    for (const def of makeDefaultProfiles()) {
      if (!existingIds.has(def.id)) cfg.profiles.push(def)
    }
  }
  if (!raw.version || raw.version < 2) {
    const deep = cfg.profiles.find(p => p.id === 'deepseek-official')
    if (deep && raw.brain && !deep.apiKeyEnc) {
      deep.apiKeyEnc = raw.brain
    }
    const gpt = cfg.profiles.find(p => p.id === 'chatgpt-plan')
    if (raw.model && raw.model !== 'deepseek-flash') {
      if (gpt) gpt.model = raw.model
      cfg.activeProfileId = 'chatgpt-plan'
    } else {
      cfg.activeProfileId = 'deepseek-official'
    }
    cfg.version = 2
  }
  if (!cfg.profiles.some(p => p.id === cfg.activeProfileId)) {
    cfg.activeProfileId = cfg.profiles[0].id
  }
  return cfg
}

function activeProfile(cfg) {
  return cfg.profiles.find(p => p.id === cfg.activeProfileId) || cfg.profiles[0]
}

function resolveApiKey(profile) {
  if (!profile) return ''
  if (profile.apiKeyEnc) {
    try {
      return decrypt(profile.apiKeyEnc)
    } catch {}
  }
  if (profile.id === 'deepseek-official') return process.env.DEEPSEEK_API_KEY || ''
  if (profile.id === 'openai-api') return process.env.OPENAI_API_KEY || ''
  if (profile.id === 'anthropic-official') return process.env.ANTHROPIC_API_KEY || ''
  return ''
}

function hasVoice(cfg) {
  return !!(cfg.voice || process.env.DOUBAO_API_KEY)
}

function resolveVoiceKey(cfg) {
  return (cfg.voice ? decrypt(cfg.voice) : '') || process.env.DOUBAO_API_KEY || ''
}

function isProfileReady(profile) {
  if (!profile) return false
  if (profile.auth === 'chatgpt') return !!profile.model
  return !!profile.model && !!profile.baseUrl && !!resolveApiKey(profile)
}

// Safe view sent to settings renderer (never exposes raw API keys).
function forRenderer(cfg) {
  return {
    activeProfileId: cfg.activeProfileId,
    profiles: cfg.profiles.map(p => {
      const preset = PRESETS.find(pr => pr.id === p.id)
      return {
        id: p.id,
        name: p.name,
        tag: p.tag || (p.builtin ? preset?.tag || '' : '自定义'),
        builtin: !!p.builtin,
        protocol: p.protocol,
        auth: p.auth || 'api_key',
        baseUrl: p.baseUrl || '',
        model: p.model || '',
        models: preset?.models || [],
        smallHeight: Number(p.smallHeight) || 720,
        effort: p.effort || 'none',
        secondLook: !!p.secondLook,
        keepTokens: Number(p.keepTokens) || 32000,
        hasKey: p.auth === 'chatgpt' ? true : !!resolveApiKey(p),
        keyUrl: preset?.keyUrl || '',
        usageUrl: preset?.usageUrl || '',
        guide: preset?.guide || [],
      }
    }),
    protocols: PROTOCOLS,
    policy: cfg.policy,
    pause: cfg.pause,
    gate: Number(cfg.gate) || 0,
    mic: cfg.mic,
    voice: hasVoice(cfg),
    top: !!cfg.top,
    showProcess: cfg.showProcess !== false,
  }
}

function applySave(cfg, file, payload) {
  const next = {
    ...cfg,
    version: 2,
    activeProfileId: String(payload.activeProfileId || cfg.activeProfileId),
    policy: String(payload.policy || cfg.policy),
    mic: String(payload.mic ?? cfg.mic),
    pause: Math.max(300, Math.min(5000, Number(payload.pause) || 500)),
    gate: Math.max(0, Math.min(0.08, Number(payload.gate) || 0)),
    top: !!payload.top,
    showProcess: payload.showProcess !== false,
  }
  if (typeof payload.voice === 'string' && payload.voice.trim()) {
    next.voice = encrypt(payload.voice.trim())
  } else if (payload.clearVoice) {
    delete next.voice
  }
  if (Array.isArray(payload.profiles) && payload.profiles.length > 0) {
    const oldMap = new Map(cfg.profiles.map(p => [p.id, p]))
    next.profiles = payload.profiles.map(p => {
      const prev = oldMap.get(p.id)
      const entry = {
        id: String(p.id || ('custom-' + Date.now())).replace(/[^-\w]/g, '').slice(0, 40) || ('custom-' + Date.now()),
        name: String(p.name || '自定义模型').trim().slice(0, 40),
        tag: String(p.tag || (p.builtin ? '' : '自定义')).slice(0, 24),
        builtin: !!p.builtin,
        protocol: PROTOCOLS.some(pr => pr.id === p.protocol) ? p.protocol : 'openai_chat',
        auth: p.auth === 'chatgpt' ? 'chatgpt' : 'api_key',
        baseUrl: String(p.baseUrl || '').trim(),
        model: String(p.model || '').trim(),
        smallHeight: Math.max(0, Math.min(1080, Number(p.smallHeight) || 720)),
        effort: ['none', 'low', 'medium', 'high'].includes(p.effort) ? p.effort : 'none',
        secondLook: !!p.secondLook,
        keepTokens: Math.max(8000, Math.min(120000, Number(p.keepTokens) || 32000)),
      }
      if (typeof p.apiKey === 'string' && p.apiKey.trim()) {
        entry.apiKeyEnc = encrypt(p.apiKey.trim())
      } else if (p.clearKey) {
        delete entry.apiKeyEnc
      } else if (prev?.apiKeyEnc) {
        entry.apiKeyEnc = prev.apiKeyEnc
      }
      return entry
    })
  }
  if (!next.profiles.some(p => p.id === next.activeProfileId)) {
    next.activeProfileId = next.profiles[0].id
  }
  fs.writeFileSync(file, JSON.stringify(next, null, 2))
  return next
}

// Build spawn arguments + environment variables for `sayhand.exe` from the active profile.
function buildLaunchSpec(cfg) {
  const p = activeProfile(cfg)
  const api = protocolToApi(p.protocol)
  const isChatgpt = p.auth === 'chatgpt'
  const apiKey = isChatgpt ? '' : resolveApiKey(p)
  const env = {
    ...process.env,
    SAYHAND_DESKTOP_PIPE: '1',
    SAYHAND_DESKTOP_API: api,
    SAYHAND_DESKTOP_PROVIDER_NAME: p.id,
    SAYHAND_DESKTOP_URL: p.baseUrl,
    SAYHAND_DESKTOP_MODEL: p.model,
    SAYHAND_DESKTOP_EFFORT: p.effort || 'none',
    SAYHAND_DESKTOP_SMALL_HEIGHT: String(p.smallHeight ?? 720),
    SAYHAND_DESKTOP_KEEP_TOKENS: String(p.keepTokens ?? 32000),
    SAYHAND_DESKTOP_SECOND_LOOK: p.secondLook ? '1' : '0',
  }
  delete env.DOUBAO_API_KEY
  delete env.DEEPSEEK_API_KEY
  delete env.OPENAI_API_KEY
  delete env.ANTHROPIC_API_KEY
  if (isChatgpt) {
    env.SAYHAND_GPT_POLICY = cfg.policy
  } else {
    env.SAYHAND_DESKTOP_KEY_ENV = 'SAYHAND_RUNTIME_API_KEY'
    env.SAYHAND_RUNTIME_API_KEY = apiKey
  }
  const baseProvider = api === 'openai' ? 'openai' : 'deepseek'
  const args = ['run', '--provider', baseProvider, '--auth', isChatgpt ? 'chatgpt' : 'api_key', '--execute', '--start']
  return { profile: p, api, isChatgpt, env, args, proxyUrl: p.baseUrl || 'https://api.openai.com' }
}

module.exports = {
  load,
  activeProfile,
  resolveApiKey,
  resolveVoiceKey,
  hasVoice,
  isProfileReady,
  forRenderer,
  applySave,
  buildLaunchSpec,
}
