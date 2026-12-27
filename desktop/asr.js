const z = require('node:zlib')
const { randomUUID } = require('node:crypto')
const WebSocket = require('ws')

// Keep both bytes of each little-endian PCM16 sample, including subarray offsets.
function pcmBytes(data) {
  if (!ArrayBuffer.isView(data)) return Buffer.from(data)
  return Buffer.from(data.buffer,data.byteOffset,data.byteLength)
}
// Detect low-energy silence frames so soft backpressure can shed silence instead of dropping the ASR socket.
function isQuietPcm(buf) {
  if (buf.length < 2) return true
  let sum = 0
  const n = buf.length >> 1
  for (let i = 0; i + 1 < buf.length; i += 2) sum += Math.abs(buf.readInt16LE(i))
  return (sum / n) < 260
}
function frame(audio, payload, last=false) {
  const data = z.gzipSync(payload)
  const header = Buffer.from([0x11, audio ? (last ? 0x22 : 0x20) : 0x10, audio ? 1 : 0x11, 0,0,0,0,0])
  header.writeUInt32BE(data.length,4)
  return Buffer.concat([header,data])
}

function decode(b) {
  if (b.length<8 || b[0]>>4!==1) throw Error('豆包响应格式错误')
  const type=b[1]>>4, flags=b[1]&15
  let i=(b[0]&15)*4
  if(type===15) throw Error('豆包服务错误 '+b.readUInt32BE(i)+'，请检查授权、额度和连接')
  if(type!==9) return {}
  if(flags&1) i+=4
  if(flags&4) i+=4
  const n=b.readUInt32BE(i)
  const data=b.subarray(i+4)
  if(n!==data.length) throw Error('语音包长度错误')
  return JSON.parse((b[2]&15)===1?z.gunzipSync(data,{maxOutputLength:8388608}):data)
}

// A response can repeat older, already committed utterances.
function collector(report) {
  let end=-1
  return msg=>{
    for(const r of [msg.result].flat()) {
      for(const u of r?.utterances||[]) {
        const t=u.text?.trim(), at=Number(u.end_time)
        if(!t || at<=end) continue
        if(u.definite===true) {
          if(!Number.isFinite(at)) continue
          end=at
          report(t,true)
        } else report(t,false)
      }
    }
  }
}

function connect(key,pause,ready,report,fail) {
  const id=randomUUID()
  const socket=new WebSocket('wss://openspeech.bytedance.com/api/v3/sauc/bigmodel_async',{
    handshakeTimeout:12000,perMessageDeflate:false,maxPayload:8388608,
    headers:{'X-Api-Key':key,'X-Api-Resource-Id':'volc.seedasr.sauc.duration',
      'X-Api-Request-Id':id,'X-Api-Connect-Id':id}
  })
  const consume=collector(report)
  let ended=false
  socket.on('open',()=>{
    const init={user:{uid:'sayhand'},audio:{format:'pcm',codec:'raw',rate:16000,bits:16,channel:1},
      request:{model_name:'bigmodel',enable_itn:true,enable_punc:true,show_utterances:true,end_window_size:pause}}
    socket.send(frame(false,JSON.stringify(init)))
    ready()
  })
  socket.on('message',b=>{
    if(ended)return
    try{consume(decode(b))}catch(e){fail(e.message)}
  })
  socket.on('unexpected-response',(_,r)=>{
    r.resume()
    if(ended)return
    const reason={401:'密钥无效，请使用豆包语音控制台 API Key',403:'请检查项目权限和流式识别 2.0 开通状态',429:'请检查并发限制和额度'}
    fail('豆包 '+r.statusCode+' · '+(reason[r.statusCode]||'服务拒绝连接'))
  })
  socket.on('error',e=>{if(!ended)fail('豆包连接失败 · '+(e.message.match(/\b[45]\d\d\b/)?.[0]||'检查网络与密钥'))})
  socket.on('close',()=>{if(!ended)fail('豆包连接已断开，请重新开始')})
  return {
    push(data){
      if(socket.bufferedAmount>256000)return fail('网络积压，已停止以免执行过期指令')
      if(socket.readyState!==1||ended)return
      const raw=pcmBytes(data)
      // Soft backpressure: shed silent frames above 48 KB (~1.5 s) so heavy screenshot uploads never kill ASR.
      if(socket.bufferedAmount>48000&&isQuietPcm(raw))return
      socket.send(frame(true,raw))
    },
    stop(){
      ended=true
      if(socket.readyState===1)socket.send(frame(true,Buffer.alloc(0),true))
      socket.close()
    }
  }
}
module.exports={pcmBytes,isQuietPcm,connect,collector,frame,decode}
