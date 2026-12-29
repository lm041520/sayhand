// Model discovery (/models) and live connection/vision/tool probe for any configured profile.

const TINY_PNG =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aK3sAAAAASUVORK5CYII='

function headersFor(protocol, apiKey) {
  if (protocol === 'anthropic') {
    return {
      'Content-Type': 'application/json',
      'x-api-key': apiKey,
      'anthropic-version': '2023-06-01',
    }
  }
  return {
    'Content-Type': 'application/json',
    Authorization: 'Bearer ' + apiKey,
  }
}

function modelsEndpoint(protocol, baseUrl) {
  const base = baseUrl.replace(/\/+$/, '')
  if (protocol === 'anthropic') return base.endsWith('/v1') ? `${base}/models` : `${base}/v1/models`
  return `${base}/models`
}

function chatEndpoint(protocol, baseUrl) {
  const base = baseUrl.replace(/\/+$/, '')
  if (protocol === 'anthropic') {
    if (base.endsWith('/messages')) return base
    return base.endsWith('/v1') ? `${base}/messages` : `${base}/v1/messages`
  }
  if (protocol === 'openai_chat') {
    return base.endsWith('/chat/completions') ? base : `${base}/chat/completions`
  }
  return base.endsWith('/responses') ? base : `${base}/responses`
}

async function listModels(profile, apiKey) {
  if (!profile.baseUrl) return { error: '请先填写 Base URL' }
  if (!apiKey) return { error: '请先填写 API Key' }
  const ctl = new AbortController()
  const timer = setTimeout(() => ctl.abort(), 10000)
  try {
    const res = await fetch(modelsEndpoint(profile.protocol, profile.baseUrl), {
      headers: headersFor(profile.protocol, apiKey),
      signal: ctl.signal,
    })
    if (!res.ok) {
      const txt = (await res.text().catch(() => '')).slice(0, 180)
      return { error: `拉取失败 (HTTP ${res.status})：${txt || res.statusText}` }
    }
    const json = await res.json()
    const raw = Array.isArray(json.data) ? json.data : Array.isArray(json.models) ? json.models : []
    const models = raw
      .map(m => (typeof m === 'string' ? m : m.id || m.name))
      .filter(Boolean)
      .sort()
    return { models }
  } catch (e) {
    return { error: e.name === 'AbortError' ? '拉取超时，请检查网络或代理' : '网络错误：' + e.message }
  } finally {
    clearTimeout(timer)
  }
}

async function testConnection(profile, apiKey) {
  if (!profile.baseUrl) return { ok: false, message: '请先填写 Base URL' }
  if (!profile.model) return { ok: false, message: '请先填写或选择模型 ID' }
  if (!apiKey) return { ok: false, message: '请先填写 API Key' }
  const url = chatEndpoint(profile.protocol, profile.baseUrl)
  let body
  if (profile.protocol === 'anthropic') {
    body = {
      model: profile.model,
      max_tokens: 32,
      messages: [
        {
          role: 'user',
          content: [
            { type: 'text', text: 'Reply with ok.' },
            { type: 'image', source: { type: 'base64', media_type: 'image/png', data: TINY_PNG.split(',')[1] } },
          ],
        },
      ],
    }
  } else if (profile.protocol === 'openai_chat') {
    body = {
      model: profile.model,
      max_tokens: 16,
      messages: [
        {
          role: 'user',
          content: [
            { type: 'text', text: 'Reply with ok.' },
            { type: 'image_url', image_url: { url: TINY_PNG } },
          ],
        },
      ],
    }
  } else {
    body = {
      model: profile.model,
      stream: false,
      input: [
        {
          role: 'user',
          content: [
            { type: 'input_text', text: 'Reply with ok.' },
            { type: 'input_image', image_url: TINY_PNG },
          ],
        },
      ],
    }
  }

  const t0 = Date.now()
  const ctl = new AbortController()
  const timer = setTimeout(() => ctl.abort(), 15000)
  try {
    const res = await fetch(url, {
      method: 'POST',
      headers: headersFor(profile.protocol, apiKey),
      body: JSON.stringify(body),
      signal: ctl.signal,
    })
    const ms = Date.now() - t0
    if (!res.ok) {
      const txt = (await res.text().catch(() => '')).slice(0, 220)
      return { ok: false, message: `HTTP ${res.status} (${ms}ms)：${txt || res.statusText}` }
    }
    return { ok: true, ms, message: `连接成功 · 视觉输入可用（${ms} ms）` }
  } catch (e) {
    return { ok: false, message: e.name === 'AbortError' ? '连接超时（15s），请检查网络/代理' : '连接失败：' + e.message }
  } finally {
    clearTimeout(timer)
  }
}

module.exports = { listModels, testConnection }
