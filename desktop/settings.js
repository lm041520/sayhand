const $ = s => document.querySelector(s)
const tabs = [...document.querySelectorAll('aside button[data-tab]')]
tabs.forEach((b, i) => {
  b.onclick = () => {
    tabs.forEach((t, j) => t.classList.toggle('active', i === j))
    for (let j = 0; j < 3; j++) $('#tab' + j).hidden = i !== j
    $('#pageTitle').textContent = b.textContent.trim()
  }
})

$('#cancel').onclick = $('#close').onclick = () => desk.action('dismiss')
document.querySelectorAll('.eye').forEach(btn => {
  btn.onclick = () => {
    const input = $('#' + btn.dataset.for)
    const show = input.type === 'password'
    input.type = show ? 'text' : 'password'
    btn.style.color = show ? '#3850d6' : ''
  }
})
document.addEventListener('click', e => {
  const btn = e.target.closest('[data-open]')
  if (btn) desk.action('openUrl', btn.dataset.open)
})
document.onkeydown = e => {
  if (e.key === 'Escape') desk.action('dismiss')
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
    e.preventDefault()
    $('#save').click()
  }
}
window.onblur = () => document.querySelectorAll('.field input').forEach(i => (i.type = 'password'))

const LEVELS = ['none', 'low', 'medium', 'high']
for (const id of ['#policyMin', '#policyMax']) {
  LEVELS.forEach((l, i) => $(id).add(new Option(['关闭 · none', '低 · low', '中 · medium', '高 · high'][i], l)))
}
$('#policyMode').onchange = () => {
  const auto = $('#policyMode').value === 'auto'
  $('#policyRange').hidden = !auto
  $('#policyFlags').hidden = !auto
}
$('#policyMin').onchange = () => {
  if ($('#policyMin').selectedIndex > $('#policyMax').selectedIndex) $('#policyMax').value = $('#policyMin').value
}
$('#policyMax').onchange = () => {
  if ($('#policyMax').selectedIndex < $('#policyMin').selectedIndex) $('#policyMin').value = $('#policyMax').value
}

let state = null
let viewingId = ''
let gptSigned = false
let gptBusy = false

function currentProfile() {
  return state.profiles.find(p => p.id === viewingId) || state.profiles[0]
}

function protoLabel(id) {
  return state?.protocols?.find(x => x.id === id)?.label || id
}

function flushEditorToProfile() {
  const p = currentProfile()
  if (!p) return
  if (p.auth === 'chatgpt') {
    if ($('#gptModel').value) p.model = $('#gptModel').value
    return
  }
  if (!p.builtin) {
    p.name = $('#fName').value.trim() || p.name
    p.protocol = $('#fProto').value
    p.baseUrl = $('#fUrl').value.trim()
  } else {
    p.protocol = $('#fProtoAdv').value
    p.baseUrl = $('#fUrlAdv').value.trim() || p.baseUrl
  }
  p.model = $('#fModel').value.trim()
  p.smallHeight = Number($('#fHeight').value) || 720
  p.effort = $('#fEffort').value
  p.keepTokens = Number($('#fKeep').value) || 32000
  p.secondLook = $('#fSecondLook').checked
  const typedKey = $('#fKey').value.trim()
  if (typedKey) {
    p.apiKey = typedKey
    p.clearKey = false
    p.hasKey = true
  }
}

function renderList() {
  const list = $('#plist')
  list.replaceChildren()
  for (const p of state.profiles) {
    const active = p.id === state.activeProfileId
    const ready = p.auth === 'chatgpt' ? gptSigned && !!p.model : !!p.hasKey && !!p.model && !!p.baseUrl
    const btn = document.createElement('button')
    btn.type = 'button'
    btn.className = 'pitem' + (p.id === viewingId ? ' viewing' : '')
    const top = document.createElement('div')
    top.className = 'pitem-top'
    const dot = document.createElement('span')
    dot.className = 'dot' + (ready ? ' ok' : '')
    const name = document.createElement('span')
    name.className = 'pitem-name'
    name.textContent = p.name
    top.append(dot, name)
    if (active) {
      const b = document.createElement('span')
      b.className = 'badge-use'
      b.textContent = '使用中'
      top.append(b)
    }
    const sub = document.createElement('div')
    sub.className = 'pitem-sub'
    sub.textContent = p.model || p.tag || p.protocol
    btn.append(top, sub)
    btn.onclick = () => {
      flushEditorToProfile()
      viewingId = p.id
      renderAll()
    }
    list.append(btn)
  }
}

function renderEditor() {
  const p = currentProfile()
  if (!p) return
  const active = p.id === state.activeProfileId
  $('#dTitle').textContent = p.name
  $('#dProtoPill').textContent = p.auth === 'chatgpt' ? 'ChatGPT OAuth' : protoLabel(p.protocol).split(' ')[0]
  $('#dDel').hidden = !!p.builtin
  $('#dUse').className = 'btn-use' + (active ? ' active' : '')
  $('#dUse').textContent = active ? '✓ 使用中' : '设为当前使用'

  const isChatgpt = p.auth === 'chatgpt'
  $('#apiForm').hidden = isChatgpt
  $('#chatgptForm').hidden = !isChatgpt

  if (!isChatgpt) {
    $('#customTop').hidden = !!p.builtin
    $('#builtinProtoBlock').hidden = !p.builtin
    $('#advBox').open = false

    $('#fName').value = p.name
    $('#fProto').value = p.protocol
    $('#fProtoAdv').value = p.protocol
    const protoMeta = state.protocols.find(x => x.id === p.protocol)
    $('#fProtoHint').textContent = protoMeta?.hint || ''
    $('#fUrl').value = p.baseUrl || ''
    $('#fUrlAdv').value = p.baseUrl || ''

    $('#fKey').value = p.apiKey || ''
    $('#fKey').type = 'password'
    $('#fKey').placeholder = p.hasKey ? '已加密保存 · 输入新密钥可替换' : '粘贴 API Key（本地加密保存）'
    $('#fKeyState').textContent = p.hasKey ? '已配置' : '待配置'
    $('#fKeyState').style.color = p.hasKey ? '#0f7662' : '#9b5f16'
    $('#btnClearKey').hidden = !p.hasKey

    $('#fModel').value = p.model || ''
    const dl = $('#modelSuggest')
    dl.replaceChildren(...(p.models || []).map(m => new Option(m, m)))
    $('#fHeight').value = String([600, 720, 1080].includes(p.smallHeight) ? p.smallHeight : 720)
    $('#fEffort').value = p.effort || 'none'
    $('#fKeep').value = String(p.keepTokens || 32000)
    $('#fSecondLook').checked = !!p.secondLook

    const links = $('#fLinks')
    links.replaceChildren()
    if (p.keyUrl) {
      const b = document.createElement('button')
      b.type = 'button'
      b.className = 'link-btn'
      b.dataset.open = p.keyUrl
      b.textContent = '获取 API Key ↗'
      links.append(b)
    }
    if (p.usageUrl) {
      const b = document.createElement('button')
      b.type = 'button'
      b.className = 'link-btn'
      b.dataset.open = p.usageUrl
      b.textContent = '查看余额 / 用量 ↗'
      links.append(b)
    }
    const gbox = $('#guideBox')
    if (p.guide?.length) {
      gbox.hidden = false
      gbox.open = false
      const ol = $('#guideList')
      ol.replaceChildren(...p.guide.map(step => {
        const li = document.createElement('li')
        li.textContent = step
        return li
      }))
    } else {
      gbox.hidden = true
    }
    $('#probeMsg').className = 'probe-msg'
    $('#probeMsg').textContent = '验证密钥与视觉模型是否可用'
  }
}

function renderFooter() {
  const act = state.profiles.find(p => p.id === state.activeProfileId)
  const msg = $('#footMsg')
  msg.className = ''
  msg.textContent = act ? `当前模型 · ${act.name}（${act.model || '未填模型'}）` : '请选择模型'
}

function renderAll() {
  renderList()
  renderEditor()
  renderFooter()
}

$('#fProto').onchange = () => {
  const protoMeta = state.protocols.find(x => x.id === $('#fProto').value)
  $('#fProtoHint').textContent = protoMeta?.hint || ''
  $('#dProtoPill').textContent = protoLabel($('#fProto').value).split(' ')[0]
}
$('#fProtoAdv').onchange = () => {
  $('#dProtoPill').textContent = protoLabel($('#fProtoAdv').value).split(' ')[0]
}

$('#btnClearKey').onclick = () => {
  const p = currentProfile()
  if (!p) return
  p.apiKey = ''
  p.clearKey = true
  p.hasKey = false
  $('#fKey').value = ''
  renderAll()
}

$('#dUse').onclick = () => {
  flushEditorToProfile()
  state.activeProfileId = viewingId
  renderAll()
}

$('#dDel').onclick = () => {
  const idx = state.profiles.findIndex(p => p.id === viewingId)
  if (idx < 0 || state.profiles[idx].builtin) return
  state.profiles.splice(idx, 1)
  if (state.activeProfileId === viewingId) state.activeProfileId = state.profiles[0].id
  viewingId = state.profiles[Math.max(0, idx - 1)].id
  renderAll()
}

$('#addCustom').onclick = () => {
  flushEditorToProfile()
  const id = 'custom-' + Date.now()
  state.profiles.push({
    id,
    name: '自定义服务',
    tag: '自定义',
    builtin: false,
    protocol: 'openai_chat',
    auth: 'api_key',
    baseUrl: 'https://api.openai.com/v1',
    model: '',
    models: [],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    hasKey: false,
  })
  viewingId = id
  renderAll()
  $('#fName').focus()
  $('#fName').select()
}

$('#btnFetchModels').onclick = async () => {
  flushEditorToProfile()
  const p = currentProfile()
  const btn = $('#btnFetchModels')
  const msg = $('#probeMsg')
  btn.disabled = true
  msg.className = 'probe-msg'
  msg.textContent = '正在拉取模型列表…'
  try {
    const r = await desk.probe('models', p)
    if (r.error) {
      msg.className = 'probe-msg err'
      msg.textContent = r.error
    } else if (r.models?.length) {
      p.models = r.models
      const dl = $('#modelSuggest')
      dl.replaceChildren(...r.models.map(m => new Option(m, m)))
      msg.className = 'probe-msg ok'
      msg.textContent = `已拉取 ${r.models.length} 个模型，可在上方输入框下拉选择`
    } else {
      msg.className = 'probe-msg'
      msg.textContent = '接口未返回模型列表，可直接手动输入模型 ID'
    }
  } finally {
    btn.disabled = false
  }
}

$('#btnTest').onclick = async () => {
  flushEditorToProfile()
  const p = currentProfile()
  const btn = $('#btnTest')
  const msg = $('#probeMsg')
  btn.disabled = true
  msg.className = 'probe-msg'
  msg.textContent = '正在测试接口与视觉输入…'
  try {
    const r = await desk.probe('test', p)
    msg.className = 'probe-msg ' + (r.ok ? 'ok' : 'err')
    msg.textContent = r.message || r.error || '测试失败'
  } finally {
    btn.disabled = false
  }
}

async function gptAccount(op) {
  const hint = $('#gptNotice')
  const tag = $('#gptSigned')
  const list = $('#gptModel')
  gptBusy = true
  for (const id of ['#gptLogin', '#gptRefresh', '#gptLogout', '#save']) $(id).disabled = true
  hint.textContent = op === 'login' ? '请在浏览器中完成授权…' : '正在读取 ChatGPT 账号…'
  try {
    let r = await desk.account(op)
    if (op === 'status' && r.signed) {
      gptSigned = true
      tag.textContent = '已登录'
      tag.className = 'pill ok'
      hint.textContent = '正在获取订阅模型…'
      r = await desk.account('models')
    }
    if (r.error) {
      hint.textContent = r.error
      return
    }
    gptSigned = !!r.signed
    const gp = state.profiles.find(p => p.auth === 'chatgpt')
    if (!gptSigned) {
      list.replaceChildren(new Option('登录后选择模型', ''))
    } else if (r.models?.length) {
      const prev = gp?.model || list.value
      const pick = r.models.find(m => m.id === prev) || r.models.find(m => m.id === 'gpt-6.1-terra') || r.models[0]
      list.replaceChildren(...r.models.map(m => new Option(m.name === m.id ? m.id : m.name + ' · ' + m.id, m.id)))
      list.value = pick.id
      if (gp) gp.model = pick.id
      if (op === 'login' && gp) state.activeProfileId = gp.id
    }
    hint.textContent = r.notice || (gptSigned ? '请选择支持图片和工具调用的订阅模型。' : '授权后，指令和截图会发送给 OpenAI。')
  } catch {
    hint.textContent = '无法读取账号，请稍后刷新'
  } finally {
    gptBusy = false
    for (const id of ['#gptLogin', '#gptLogout', '#save']) $(id).disabled = false
    tag.textContent = gptSigned ? '已登录' : '未登录'
    tag.className = 'pill' + (gptSigned ? ' ok' : '')
    $('#gptLogout').hidden = !gptSigned
    $('#gptLogin').textContent = gptSigned ? '重新授权' : '登录 ChatGPT'
    $('#gptRefresh').disabled = !gptSigned
    list.disabled = !gptSigned
    renderList()
    renderFooter()
  }
}
$('#gptLogin').onclick = () => gptAccount('login')
$('#gptRefresh').onclick = () => gptAccount('models')
$('#gptLogout').onclick = () => gptAccount('logout')
$('#gptModel').onchange = () => {
  const gp = state.profiles.find(p => p.auth === 'chatgpt')
  if (gp) gp.model = $('#gptModel').value
  renderList()
  renderFooter()
}

$('#save').onclick = async () => {
  flushEditorToProfile()
  const act = state.profiles.find(p => p.id === state.activeProfileId)
  const msg = $('#footMsg')
  msg.className = ''
  if (!act) {
    msg.textContent = '请先选择一个模型服务'
    msg.className = 'err'
    return
  }
  if (act.auth === 'chatgpt' && (!gptSigned || !act.model)) {
    msg.textContent = '当前选用 ChatGPT 订阅，请先登录并选择模型'
    msg.className = 'err'
    return
  }
  if (act.auth !== 'chatgpt' && (!act.baseUrl || !act.model)) {
    msg.textContent = `请先完善「${act.name}」的 Base URL 和模型 ID`
    msg.className = 'err'
    return
  }
  const policy = [
    $('#policyMode').value,
    $('#policyMin').value,
    $('#policyMax').value,
    +$('#policyRetry').checked,
    +$('#policyFast').checked,
  ].join(',')
  try {
    const ok = await desk.save({
      activeProfileId: state.activeProfileId,
      profiles: state.profiles,
      policy,
      voice: $('#voice').value,
      clearVoice: $('#clearVoice').checked,
      mic: $('#mic').value,
      pause: $('#pause').value,
      gate: Number($('#gate').value) || 0,
      top: $('#top').checked,
      showProcess: $('#showProcess').checked,
    })
    if (ok) desk.action('dismiss')
    else {
      msg.textContent = '请先结束当前会话再保存'
      msg.className = 'err'
    }
  } catch {
    msg.textContent = '保存失败，请检查本地权限'
    msg.className = 'err'
  }
}

desk.profile().then(async p => {
  state = p
  viewingId = p.activeProfileId
  for (const sel of ['#fProto', '#fProtoAdv']) {
    $(sel).replaceChildren(...p.protocols.map(pr => new Option(pr.label, pr.id)))
  }
  if (p.voice) {
    $('#vState').textContent = '已配置'
    $('#vState').className = 'pill ok'
    $('#voice').placeholder = '已配置 · 输入新密钥可替换'
  }
  const [mode, min, max, retry, fast] = (p.policy || 'auto,none,high,1,1').split(',')
  $('#policyMode').value = mode || 'auto'
  $('#policyMin').value = min || 'none'
  $('#policyMax').value = max || 'high'
  $('#policyRetry').checked = retry === '1'
  $('#policyFast').checked = fast === '1'
  $('#policyMode').onchange()

  $('#pause').value = String(p.pause || 500)
  $('#gate').value = String(p.gate || 0)
  $('#top').checked = !!p.top
  $('#showProcess').checked = p.showProcess !== false

  const gp = state.profiles.find(x => x.auth === 'chatgpt')
  if (gp?.model) $('#gptModel').replaceChildren(new Option(gp.model, gp.model, true, true))

  renderAll()
  gptAccount('status')

  try {
    let n = 0
    for (const d of await navigator.mediaDevices.enumerateDevices()) {
      if (d.kind === 'audioinput' && d.deviceId && !['default', 'communications'].includes(d.deviceId)) {
        n++
        $('#mic').add(new Option(d.label || '麦克风 ' + n, d.deviceId))
      }
    }
    if (p.mic && !Array.from($('#mic').options).some(o => o.value === p.mic)) {
      $('#mic').add(new Option('上次选择的麦克风', p.mic))
    }
    $('#mic').value = p.mic || ''
  } catch {}
})
