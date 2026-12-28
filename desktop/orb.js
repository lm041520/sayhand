const $=s=>document.querySelector(s),c=$('canvas'),ctx=c.getContext('2d')
let live=false,listening=false,working=false,level=0,seq=0,stream,ac,timer,pass=false,lastDraw=0

// Multi-layer luminous aurora gradients cached once for smooth 60fps rendering.
const baseGrad=ctx.createRadialGradient(-24,-34,6,0,0,86)
;[
  [0,'#ffffff'],
  [.26,'#d8f6ff'],
  [.58,'#69b8ff'],
  [.84,'#6b66f6'],
  [1,'#a76cf9']
].forEach(([s,col])=>baseGrad.addColorStop(s,col))

const waveGrads=[
  ['#22d3eecc','#6366f1cc'],
  ['#38bdf8b8','#8b5cf6d4'],
  ['#a5f3fce6','#e879f9a8'],
  ['#ffffff52','#ffffffeb']
].map(([a,b])=>{
  const g=ctx.createLinearGradient(-56,-12,56,54)
  g.addColorStop(0,a);g.addColorStop(1,b)
  return g
})

const glassTop=ctx.createRadialGradient(-28,-42,4,-20,-34,62)
glassTop.addColorStop(0,'rgba(255,255,255,0.82)')
glassTop.addColorStop(.48,'rgba(255,255,255,0.22)')
glassTop.addColorStop(1,'rgba(255,255,255,0)')

const rimGrad=ctx.createLinearGradient(-72,-72,72,72)
rimGrad.addColorStop(0,'rgba(255,255,255,0.92)')
rimGrad.addColorStop(.5,'rgba(176,204,255,0.35)')
rimGrad.addColorStop(1,'rgba(128,104,248,0.42)')

function paint(time){
  requestAnimationFrame(paint)
  const activeMode=live||listening||working||level>0.015
  if(!activeMode && time-lastDraw<48)return
  lastDraw=time
  const a=time*.001, r=78+level*7
  ctx.clearRect(0,0,180,180)
  ctx.save()
  ctx.translate(90,90)

  // Soft outer energy halo when voice or model is active
  if(working||level>0.02){
    const haloR=82+Math.sin(a*3.6)*3+level*6
    const halo=ctx.createRadialGradient(0,0,62,0,0,haloR+8)
    halo.addColorStop(0,working?'rgba(116,96,246,0.35)':'rgba(56,189,248,0.3)')
    halo.addColorStop(1,'rgba(116,96,246,0)')
    ctx.beginPath();ctx.arc(0,0,haloR+8,0,6.2832)
    ctx.fillStyle=halo;ctx.fill()
  }

  // Main clipped sphere
  ctx.beginPath();ctx.arc(0,0,r,0,6.2832)
  ctx.fillStyle=baseGrad;ctx.fill();ctx.clip()

  // Flowing iridescent liquid silk waves
  ctx.save()
  ctx.rotate(.28*Math.sin(a*.65)-.32)
  const speed=working?3.6:(listening?2.8:(live?2.0:.95))
  const amp=15+level*21+(working?4:0)
  for(let j=0;j<4;j++){
    ctx.beginPath();ctx.moveTo(-98,98)
    const phase=a*speed+j*1.55, base=15*j-24
    for(let x=-98;x<=98;x+=4){
      const y=base+amp*Math.sin(.042*x+phase)+7*Math.cos(.068*x-a*1.2+j)
      ctx.lineTo(x,y)
    }
    ctx.lineTo(98,98)
    ctx.fillStyle=waveGrads[j];ctx.fill()
    ctx.strokeStyle=j===3?'rgba(255,255,255,0.72)':'rgba(255,255,255,0.34)'
    ctx.lineWidth=j===3?1.6:1
    ctx.stroke()
  }
  ctx.restore()

  // Crisp top-left crystal specular highlight & inner rim
  ctx.fillStyle=glassTop
  ctx.fillRect(-90,-90,180,180)
  ctx.beginPath();ctx.ellipse(-25,-42,22,10,-.58,0,6.2832)
  ctx.fillStyle='rgba(255,255,255,0.52)';ctx.fill()
  ctx.beginPath();ctx.arc(0,0,r-1.5,0,6.2832)
  ctx.strokeStyle=rimGrad;ctx.lineWidth=3;ctx.stroke()

  ctx.restore()
  level*=.92
}
requestAnimationFrame(paint)

const pill=$('main'),orbWrap=$('.orb-wrap')
let dragId=null,sx=0,sy=0,moved=false,onOrb=false
pill.onpointerdown=e=>{
  if(e.button!==0||e.target.closest('button'))return
  dragId=e.pointerId;sx=e.screenX;sy=e.screenY;moved=false;onOrb=!!e.target.closest('.orb-wrap')
  pill.setPointerCapture(dragId)
  setPass(false)
  desk.action('dragStart')
}
pill.onpointermove=e=>{
  if(e.pointerId!==dragId)return
  if(!moved&&Math.hypot(e.screenX-sx,e.screenY-sy)>3){
    moved=true
    pill.classList.add('dragging')
  }
  if(moved)desk.action('dragMove')
}
function endDrag(e){
  if(e.pointerId!==dragId)return
  const toggle=!moved&&e.type==='pointerup'&&onOrb
  if(pill.hasPointerCapture(dragId))pill.releasePointerCapture(dragId)
  dragId=null;moved=false;onOrb=false
  pill.classList.remove('dragging')
  desk.action('dragEnd')
  if(toggle)pill.classList.toggle('fold')
}
pill.onpointerup=pill.onpointercancel=endDrag

$('#gear').onclick=()=>desk.action('settings')
$('#quit').onclick=()=>desk.action('quit')
$('#run').onclick=()=>desk.action(live?'stop':'start')

function setPass(p){
  if(dragId!==null)p=false
  if(p!==pass){pass=p;desk.action('pass',p)}
}
document.onmousemove=e=>setPass(!e.target.closest('main'))

const flow=$('#flow'),fTask=$('#fTask'),fFast=$('#fFast'),fTag=$('#fTag')
const fMark=$('#fMark'),fCurr=$('#fCurr')
let lastProg=null

function setWorking(on){
  working=!!on
  pill.classList.toggle('active-work',working)
}

function hideFlow(){
  clearTimeout(timer)
  lastProg=null
  setWorking(false)
  flow.className='hidden'
}

function renderFlow({stage='hint',task='',tag='',fast=false,detail='',mark='▸',autoHide=0}){
  clearTimeout(timer)
  if(!detail&&!task){hideFlow();return}
  flow.className='stage-'+stage
  fTask.textContent=task||'Sayhand'
  fFast.hidden=!fast
  fTag.hidden=!tag
  if(tag)fTag.textContent=tag
  fMark.textContent=mark
  fCurr.textContent=detail||task
  setWorking(['thinking','planning','acting','waiting'].includes(stage))
  if(autoHide>0)timer=setTimeout(hideFlow,autoHide)
}

function showProgress(p){
  if(!p||p.stage==='idle'){hideFlow();return}
  lastProg=p
  const stageMeta={
    thinking:['思考中',p.secs>0?`思考 ${p.secs}s`:'分析画面','◈',0],
    planning:['规划中','深度规划','◈',0],
    acting:['执行中','执行中','▸',0],
    waiting:['等待中','等待画面','⋯',0],
    confirm:['需要确认','请说“确认”或“取消”','!',0],
    done:['已完成','完成','✓',3600],
    paused:['已暂停','已暂停','‖',5000],
    error:['提醒','异常','!',7500]
  }[p.stage]||['进行中','','▸',4500]
  const title=p.task?`◆ ${p.task}`:stageMeta[0]
  renderFlow({
    stage:p.stage,
    task:title,
    tag:stageMeta[1],
    fast:!!p.fast,
    detail:p.detail||stageMeta[0],
    mark:stageMeta[2],
    autoHide:stageMeta[3]
  })
}

function caption(t,cls='hint'){
  if(!t){hideFlow();return}
  // Keep structured live status intact when plain stdout lines arrive alongside @progress.
  if(cls==='step'&&lastProg&&!['idle','done'].includes(lastProg.stage)){
    if(/^(→|◆|…|✓)/.test(t))return
  }
  const meta={
    partial:['正在聆听…','实时识别','“',4000],
    final:['已收到指令','识别完成','“',5200],
    step:['执行动态','',t.startsWith('✓')?'✓':'▸',4500],
    done:['任务完成','完成','✓',3600],
    alert:['需要留意','提醒','!',8000],
    hint:['Sayhand','','•',4000]
  }[cls]||['Sayhand','','•',4000]
  renderFlow({
    stage:cls,
    task:meta[0],
    tag:meta[1],
    detail:cls==='partial'||cls==='final'?`${t}”`:t,
    mark:meta[2],
    autoHide:meta[3]
  })
}

function release(){seq++;listening=false;setWorking(false);pill.classList.remove('listening');stream?.getTracks().forEach(t=>t.stop());ac?.close();ac=null;stream=null}
async function listen(opts){
  const mic=typeof opts==='string'?opts:(opts?.mic||'')
  const gate=typeof opts==='object'?Number(opts?.gate)||0:0
  const id=++seq
  try{
    const s=await navigator.mediaDevices.getUserMedia({audio:{deviceId:mic?{exact:mic}:undefined,channelCount:1,echoCancellation:true,noiseSuppression:true}})
    if(seq!==id){s.getTracks().forEach(t=>t.stop());return}
    stream=s
    s.getAudioTracks()[0].onended=()=>{if(seq===id)desk.action('failed')}
    ac=new AudioContext({sampleRate:16000})
    await ac.audioWorklet.addModule('pcm.js')
    if(seq!==id)return
    const w=new AudioWorkletNode(ac,'pcm')
    if(gate>0)w.port.postMessage({gate})
    w.port.onmessage=({data})=>{
      if(seq!==id)return
      for(const x of data)level=Math.max(level,Math.min(1,Math.abs(x)/5500))
      desk.action('pcm',data)
    }
    ac.createMediaStreamSource(s).connect(w).connect(ac.destination)
    await ac.resume()
    if(seq===id){
      listening=true
      pill.classList.add('listening')
      $('#dot').className='on'
      $('#label span').textContent='正在监听'
      caption('已启用真实控制 · 连按两次 Esc 停止任务','hint')
    }
  }catch{if(seq===id)desk.action('failed')}
}
const formatModel=m=>m==='deepseek-flash'?'DeepSeek Flash':m
function modelName(){
  desk.profile().then(p=>{$('#label small').textContent=formatModel(p.model)})
}
desk.on((k,t)=>{
  if(k==='hint'&&!live)modelName()
  if(k==='reasoning'){
    if(live)$('#label small').textContent='实控 · '+t
    return
  }
  if(k==='progress')return showProgress(t)
  if(k==='listen')return listen(t)
  if(k==='off'||k==='connecting'){
    live=k==='connecting'
    if(!live){release();modelName()}
    $('#run').classList.toggle('live',live)
    $('#run').textContent=live?'结束':'开始'
    $('#dot').className=live?'wait':''
    $('#label span').textContent=live?'连接中':'Sayhand'
    if(live)$('#label small').textContent='实际控制'
  }
  const cls=k==='partial'?'partial':k==='final'?'final':k==='alert'?'alert':k==='step'?(t?.startsWith('✓')?'done':'step'):'hint'
  caption(t,cls)
})
desk.profile().then(p=>{
  $('#label small').textContent=formatModel(p.model)
  if(!p.voice||(p.model==='deepseek-flash'&&!p.brain))caption('首次使用 · 点击齿轮配置密钥','hint')
})
