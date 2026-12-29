// Declarative provider presets for Sayhand Desktop.
// Adding a new OpenAI-compatible provider only requires adding an entry here.

const PROTOCOLS = [
  { id: 'deepseek_responses', label: 'DeepSeek Responses', api: 'deepseek', hint: '支持 720p 14px 对齐、second_look 局部精瞄与 3.5s plain 竞速' },
  { id: 'openai_responses', label: 'OpenAI Responses', api: 'openai', hint: '支持 WebSocket 长连接续接（OpenAI 官方 / ChatGPT 订阅）' },
  { id: 'openai_chat', label: 'OpenAI Chat 兼容 (/v1/chat/completions)', api: 'openai_chat', hint: '通用协议：OpenRouter、百炼、方舟、硅基流动、智谱、中转站、Ollama 等' },
  { id: 'anthropic', label: 'Anthropic Messages (/v1/messages)', api: 'anthropic', hint: 'Claude 原生协议，自动启用 ephemeral 90% 提示词缓存' },
]

const PRESETS = [
  {
    id: 'deepseek-official',
    name: 'DeepSeek 官方',
    tag: '推荐 · 极速省费',
    protocol: 'deepseek_responses',
    auth: 'api_key',
    baseUrl: 'https://api.deepseek.com',
    model: 'deepseek-flash',
    models: ['deepseek-flash'],
    smallHeight: 720,
    effort: 'low',
    secondLook: true,
    keepTokens: 44000,
    keyUrl: 'https://platform.deepseek.com/api_keys',
    usageUrl: 'https://platform.deepseek.com/usage',
    guide: [
      '打开 DeepSeek 开放平台（platform.deepseek.com）登录并充值少量余额（10 元可用很久）。',
      '进入「API Keys」创建新密钥并复制（仅显示一次），粘贴到上方 API Key 即可。',
    ],
  },
  {
    id: 'chatgpt-plan',
    name: 'ChatGPT 订阅',
    tag: 'Plus / Pro 授权',
    protocol: 'openai_responses',
    auth: 'chatgpt',
    baseUrl: 'https://api.openai.com/v1',
    model: 'gpt-6.1-terra',
    models: [],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    usageUrl: 'https://chatgpt.com/settings/usage',
    guide: [
      '点击下方「登录 ChatGPT」，在浏览器完成官方 OAuth 授权（无需 API Key）。',
      '授权后刷新模型列表，选择支持图片和工具调用的模型即可使用。',
    ],
  },
  {
    id: 'openai-api',
    name: 'OpenAI API',
    tag: '官方 Responses',
    protocol: 'openai_responses',
    auth: 'api_key',
    baseUrl: 'https://api.openai.com/v1',
    model: 'gpt-6.1-terra',
    models: ['gpt-6.1-terra', 'gpt-4.1', 'gpt-4o'],
    smallHeight: 600,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://platform.openai.com/api-keys',
    guide: [
      '在 OpenAI Platform 创建 API Key 并粘贴到上方。',
      '使用 WebSocket 长连接续接上下文，首动响应约 0.8 秒。',
    ],
  },
  {
    id: 'anthropic-official',
    name: 'Anthropic Claude',
    tag: '长任务强',
    protocol: 'anthropic',
    auth: 'api_key',
    baseUrl: 'https://api.anthropic.com',
    model: 'claude-sonnet-4-5',
    models: ['claude-sonnet-4-5', 'claude-opus-4-1', 'claude-3-7-sonnet-latest'],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://console.anthropic.com/settings/keys',
    guide: [
      '在 Anthropic Console 创建 API Key（x-api-key 鉴权）。',
      '已自动为系统提示词和历史对话打上 ephemeral 缓存断点，显著降低多轮费用。',
    ],
  },
  {
    id: 'openrouter',
    name: 'OpenRouter',
    tag: '聚合多模型',
    protocol: 'openai_chat',
    auth: 'api_key',
    baseUrl: 'https://openrouter.ai/api/v1',
    model: 'anthropic/claude-sonnet-4',
    models: ['anthropic/claude-sonnet-4', 'openai/gpt-4o', 'google/gemini-2.5-pro', 'qwen/qwen2.5-vl-72b-instruct'],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://openrouter.ai/keys',
    guide: [
      '在 OpenRouter 获取 API Key，一个 Key 即可调用 Claude / GPT / Gemini / Qwen 等视觉模型。',
      '请确保所选模型支持 Vision（图像输入）与 Function Calling（工具调用）。',
    ],
  },
  {
    id: 'bailian',
    name: '阿里云百炼 (Qwen-VL)',
    tag: '国内直连',
    protocol: 'openai_chat',
    auth: 'api_key',
    baseUrl: 'https://dashscope.aliyuncs.com/compatible-mode/v1',
    model: 'qwen-vl-max',
    models: ['qwen-vl-max', 'qwen2.5-vl-72b-instruct', 'qwen-vl-plus'],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://bailian.console.aliyun.com/?apiKey=1',
    guide: [
      '登录阿里云百炼控制台创建 API Key，默认走 OpenAI Chat 兼容模式（国内直连低延迟）。',
      '推荐模型：qwen-vl-max 或 qwen2.5-vl-72b-instruct。',
    ],
  },
  {
    id: 'volc-ark',
    name: '火山方舟 (豆包视觉)',
    tag: '国内直连',
    protocol: 'openai_chat',
    auth: 'api_key',
    baseUrl: 'https://ark.cn-beijing.volces.com/api/v3',
    model: 'doubao-1-5-vision-pro-32k-250115',
    models: ['doubao-1-5-vision-pro-32k-250115', 'doubao-seed-1-6-vision-250815'],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://console.volcengine.com/ark/region:ark+cn-beijing/apiKey',
    guide: [
      '在火山方舟控制台创建 API Key，并填写已开通视觉模型的 Model ID 或推理接入点 ID（ep-...）。',
    ],
  },
  {
    id: 'siliconflow',
    name: '硅基流动',
    tag: 'OpenAI 兼容',
    protocol: 'openai_chat',
    auth: 'api_key',
    baseUrl: 'https://api.siliconflow.cn/v1',
    model: 'Qwen/Qwen2.5-VL-72B-Instruct',
    models: ['Qwen/Qwen2.5-VL-72B-Instruct', 'Pro/Qwen/Qwen2.5-VL-7B-Instruct'],
    smallHeight: 720,
    effort: 'none',
    secondLook: false,
    keepTokens: 32000,
    keyUrl: 'https://cloud.siliconflow.cn/account/ak',
    guide: [
      '在硅基流动创建 API Key，选择支持图像输入和工具调用的视觉模型即可。',
    ],
  },
]

const ALLOWED_URLS = new Set([
  'https://console.volcengine.com/speech',
  ...PRESETS.flatMap(p => [p.keyUrl, p.usageUrl].filter(Boolean)),
])

function protocolToApi(protocol) {
  return PROTOCOLS.find(p => p.id === protocol)?.api || 'openai_chat'
}

function makeDefaultProfiles() {
  return PRESETS.map(p => ({
    id: p.id,
    name: p.name,
    tag: p.tag,
    builtin: true,
    protocol: p.protocol,
    auth: p.auth,
    baseUrl: p.baseUrl,
    model: p.model,
    smallHeight: p.smallHeight,
    effort: p.effort,
    secondLook: p.secondLook,
    keepTokens: p.keepTokens,
  }))
}

module.exports = { PROTOCOLS, PRESETS, ALLOWED_URLS, protocolToApi, makeDefaultProfiles }
