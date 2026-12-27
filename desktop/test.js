const assert=require('node:assert/strict')
const {frame,decode,collector}=require('./asr')
const pkt=frame(false,JSON.stringify({result:{text:'测试'}}))
pkt[1]=0x90
assert.equal(decode(pkt).result.text,'测试')
const seq=Buffer.concat([pkt.subarray(0,4),Buffer.alloc(4),pkt.subarray(4)])
seq[1]=0x91
assert.equal(decode(seq).result.text,'测试')
assert.throws(()=>decode(pkt.subarray(0,10)))
assert.equal(frame(true,Buffer.alloc(3200))[1],32)
const samples=new Int16Array([0,32767,-32768,-1,0]).subarray(1,4)
const {pcmBytes,isQuietPcm}=require('./asr')
assert.equal(pcmBytes(samples).toString('hex'),'ff7f0080ffff')
assert.equal(pcmBytes(new Int16Array(1600)).length,3200)
assert.equal(pcmBytes(new Int16Array(640)).length,1280)
assert.equal(isQuietPcm(pcmBytes(new Int16Array(640))),true)
assert.equal(isQuietPcm(pcmBytes(new Int16Array(640).fill(1800))),false)
const seen=[]
const send=collector((t,done)=>{if(done)seen.push(t)})
const one={text:'打开',end_time:800,definite:false}
send({result:{utterances:[one]}})
assert.equal(seen.length,0)
one.definite=true
send({result:{utterances:[one]}})
send({result:[{utterances:[one,{...one,text:'计算器',end_time:1400}]}]})
assert.deepEqual(seen,['打开','计算器'])
assert.deepEqual(require('./account').parse('* gpt-6.1-terra  Terra\n  gpt-x  X\n用量和上限：'),[{id:'gpt-6.1-terra',name:'Terra'},{id:'gpt-x',name:'X'}])
assert.equal(require('./account').parseProxyRule('PROXY 127.0.0.1:7897; DIRECT'),'http://127.0.0.1:7897')
assert.equal(require('./account').parseProxyRule('DIRECT'),'')
console.log('ASR packets, partials and replay: OK')
const {fit}=require('./bounds')
const left={x:-1920,y:32,width:1920,height:1048}
assert.deepEqual(fit(-2100,0,left),{x:-1920,y:32,width:452,height:214})
assert.deepEqual(fit(200,1200,left),{x:-452,y:866,width:452,height:214})
const {envWithProxy,parseProxyRule}=require('./account')
assert.equal(parseProxyRule('DIRECT; PROXY localhost:80'),'')
async function testRouting(){
  const resolve=async url=>url.includes('auth.')?'PROXY localhost:7897':'DIRECT; PROXY localhost:80'
  const split=await envWithProxy('https://api.openai.com',{},resolve)
  assert.equal(split.SAYHAND_API_ROUTE,'DIRECT')
  assert.equal(split.SAYHAND_AUTH_ROUTE,'http://localhost:7897')
  const directCn=await envWithProxy('https://api.deepseek.com',{},async()=>'PROXY 127.0.0.1:7897')
  assert.equal(directCn.SAYHAND_API_ROUTE,'DIRECT')
  assert.equal(directCn.HTTPS_PROXY,undefined)
  const manual={HTTPS_PROXY:'http://localhost:8080'}
  assert.deepEqual(await envWithProxy('https://api.openai.com',manual,resolve),manual)
  console.log('Route priority, split domains and screen bounds: OK')
}
testRouting().catch(e=>{console.error(e);process.exitCode=1})
