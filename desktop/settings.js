const $=s=>document.querySelector(s),tabs=[...document.querySelectorAll('aside button')]
tabs.forEach((b,i)=>b.onclick=()=>{
  tabs.forEach((t,j)=>t.classList.toggle('active',i===j))
  document.querySelectorAll('section').forEach((s,j)=>s.hidden=i!==j)
  $('header').textContent=b.textContent
})
$('#cancel').onclick=$('#close').onclick=()=>desk.action('dismiss')
document.querySelectorAll('.eye').forEach(btn=>{
  btn.onclick=()=>{
    const input=$('#'+btn.dataset.for)
    const show=input.type==='password'
    input.type=show?'text':'password'
    btn.style.color=show?'#3850d6':''
  }
})
document.querySelectorAll('[data-open]').forEach(btn=>{
  btn.onclick=()=>desk.action('openUrl',btn.dataset.open)
})
document.querySelectorAll('.guide-toggle').forEach(btn=>{
  btn.onclick=()=>{
    const box=$('#'+btn.dataset.guide)
    const open=box.hidden
    box.hidden=!open
    btn.setAttribute('aria-expanded',String(open))
    btn.textContent=open?'收起步骤 ▴':'详细配置步骤 ▾'
    if(open)box.scrollIntoView({block:'nearest'})
  }
})
document.onkeydown=e=>{
  if(e.key==='Escape')desk.action('dismiss')
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='s'){e.preventDefault();$('#save').click()}
}
const levels=['none','low','medium','high']
for(const id of ['#mode','#min','#max']){
  levels.forEach((l,i)=>$(id).add(new Option(['关闭 · none','低 · low','中 · medium','高 · high'][i],l)))
}
function limits(open){
  $('#limits').hidden=!open
  $('#advanced').setAttribute('aria-expanded',String(open))
  $('#advanced').textContent=open?'收起规则 ▴':'调节范围与规则 ▾'
  if(open)$('#limits').scrollIntoView({block:'nearest'})
}
$('#advanced').onclick=()=>limits($('#limits').hidden)
$('#mode').onchange=()=>{
  $('#advanced').hidden=$('#mode').value!=='auto'
  if($('#advanced').hidden)limits(false)
}
$('#min').onchange=()=>{if($('#min').selectedIndex>$('#max').selectedIndex)$('#max').value=$('#min').value}
$('#max').onchange=()=>{if($('#max').selectedIndex<$('#min').selectedIndex)$('#min').value=$('#max').value}
function policy(){
  return [$('#mode').value,$('#min').value,$('#max').value,+$('#retry').checked,+$('#fast').checked].join(',')
}
let gpt=false,signed=false,busy=true
const list=$('#model'),msg=$('footer span')
function render(){
  for(const [id,btn,chosen] of [['#deep','#useDeep',!gpt],['#gpt','#useGPT',gpt]]){
    $(id).classList.toggle('selected',chosen)
    $(btn).textContent=chosen?'✓ 已选用':'选用'
    $(btn).setAttribute('aria-pressed',String(chosen))
  }
  $('#useGPT').disabled=!signed||!list.value
  $('#save').disabled=busy
  msg.className=''
  msg.textContent='桌面模型 · '+(gpt?list.value||'请选择 GPT 模型':'DeepSeek Flash')
}
$('#useDeep').onclick=()=>{gpt=false;render()}
$('#useGPT').onclick=list.onchange=()=>{gpt=true;render()}
window.onblur=()=>document.querySelectorAll('.field input').forEach(i=>i.type='password')
$('#save').disabled=true
desk.profile().then(async p=>{
  for(const [key,tag] of [['voice','#v'],['brain','#b']]){
    if(p[key]){
      $(tag).textContent='已配置';$(tag).className='ok'
      $('#'+key).placeholder='已配置 · 输入新密钥可替换'
    }
  }
  const [mode,min,max,retry,fast]=p.policy.split(',')
  $('#mode').value=mode
  $('#min').value=min
  $('#max').value=max
  $('#retry').checked=retry==='1'
  $('#fast').checked=fast==='1'
  $('#mode').onchange()
  gpt=p.model!=='deepseek-flash'
  if(gpt)list.replaceChildren(new Option(p.model,p.model,true,true))
  render()
  account('status')
  $('#pause').value=p.pause
  $('#gate').value=String(p.gate||0)
  $('#top').checked=p.top
  $('#showProcess').checked=p.showProcess!==false
  let n=0
  for(const d of await navigator.mediaDevices.enumerateDevices()){
    if(d.kind==='audioinput'&&d.deviceId&&!['default','communications'].includes(d.deviceId)){
      n++
      $('#mic').add(new Option(d.label||'麦克风 '+n,d.deviceId))
    }
  }
  if(p.mic&&!Array.from($('#mic').options).some(o=>o.value===p.mic))$('#mic').add(new Option('上次选择的麦克风',p.mic))
  $('#mic').value=p.mic
})
$('#save').onclick=async()=>{
  const msg=$('footer span')
  msg.className=''
  try{
    if(gpt&&(!signed||!list.value)){msg.textContent='请先登录并选择 ChatGPT 模型';msg.className='err';return}
    const ok=await desk.save({policy:policy(),model:gpt?list.value:'deepseek-flash',voice:$('#voice').value,brain:$('#brain').value,clear:$('#clear').checked,
      mic:$('#mic').value,pause:$('#pause').value,gate:Number($('#gate').value)||0,top:$('#top').checked,showProcess:$('#showProcess').checked})
    if(ok)desk.action('dismiss')
    else{msg.textContent='请先结束会话';msg.className='err'}
  }catch{msg.textContent='保存失败，请检查本地权限';msg.className='err'}
}
async function account(op){
  const hint=$('#notice'),tag=$('#signed')
  const btns=['#login','#refresh','#logout','#save'].map($)
  busy=true
  btns.forEach(b=>b.disabled=true)
  hint.textContent=op==='login'?'请在浏览器中完成授权…':'正在读取账号信息…'
  try{
    let r=await desk.account(op)
    if(op==='status'&&r.signed){
      signed=true
      tag.textContent='已登录';tag.className='ok'
      hint.textContent='正在获取订阅模型…'
      r=await desk.account('models')
    }
    if(r.error){hint.textContent=r.error;return}
    signed=r.signed
    if(!signed){
      list.replaceChildren(new Option('登录后选择模型',''))
      if(op==='logout')gpt=false
    }else if(r.models?.length){
      const previous=list.value
      const pick=r.models.find(m=>m.id===previous)||r.models.find(m=>m.id==='gpt-6.1-terra')||r.models[0]
      list.replaceChildren(...r.models.map(m=>new Option(m.name===m.id?m.id:m.name+' · '+m.id,m.id)))
      if(previous&&!r.models.some(m=>m.id===previous)){
        list.add(new Option(previous+' · 不在当前列表',previous))
        list.value=previous
      }else list.value=pick.id
      if(op==='login')gpt=true
    }
    hint.textContent=r.notice||(signed?'请选择支持图片和工具调用的模型。':'授权后，指令和截图会发送给 OpenAI。')
  }catch{hint.textContent='无法读取账号，请稍后刷新'}
  finally{
    busy=false
    btns.forEach(b=>b.disabled=false)
    tag.textContent=signed?'已登录':'未登录'
    tag.className=signed?'ok':''
    $('#logout').hidden=!signed
    $('#login').textContent=signed?'重新授权':'登录 ChatGPT'
    $('#refresh').disabled=!signed
    list.disabled=!signed
    render()
  }
}
$('#login').onclick=()=>account('login')
$('#refresh').onclick=()=>account('models')
$('#logout').onclick=()=>account('logout')
