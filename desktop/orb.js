const $=s=>document.querySelector(s),c=$('canvas'),ctx=c.getContext('2d')
let live=false,listening=false,level=0,seq=0,stream,ac,timer,pass=false,lastDraw=0

// Cache gradients once instead of allocating 5 gradients every frame.
const waveGrads=[
  ['#21c7ffab','#9675ffbb'],
  ['#4d7dff92','#4834e9cc'],
  ['#b3ffffee','#edb9ff99'],
  ['#ffffff40','#ffffffee']
].map(([a,b])=>{
  const g=ctx.createLinearGradient(-45,0,45,45)
  g.addColorStop(0,a);g.addColorStop(1,b)
  return g
})
const baseGrad=ctx.createRadialGradient(-20,-35,3,0,0,76)
;['#fff','#d3f5ff','#77c4ff','#8381f9','#f8eaff'].forEach((x,i)=>baseGrad.addColorStop([0,.42,.7,.94,1][i],x))

function paint(time){
  requestAnimationFrame(paint)
  // Adaptive cadence: ~20fps calm breathing when idle, full display refresh when active.
  const activeMode=live||listening||level>0.015
  if(!activeMode && time-lastDraw<48)return
  lastDraw=time
  const a=time*.001, r=70+level*8
  ctx.clearRect(0,0,168,168);ctx.save();ctx.translate(84,84)
  ctx.beginPath();ctx.arc(0,0,r,0,6.2832)
  ctx.fillStyle=baseGrad;ctx.fill();ctx.clip()
  ctx.rotate(.25*Math.sin(a*.7)-.35)
  const speed=listening?3.2:(live?2.2:1)
  const amp=16+level*19
  for(let j=0;j<4;j++){
    ctx.beginPath();ctx.moveTo(-90,90)
    const phase=a*speed+j*1.6, base=14*j-22
    for(let x=-90;x<=90;x+=4)ctx.lineTo(x,base+amp*Math.sin(.044*x+phase)+8*Math.cos(.07*x-a))
    ctx.lineTo(90,90)
    ctx.fillStyle=waveGrads[j];ctx.fill();ctx.strokeStyle='#ffffff68';ctx.stroke()
  }
  ctx.restore()
  level*=.93
}
requestAnimationFrame(paint)

const pill=$('main')
let dragId=null,sx=0,sy=0,moved=false,onCanvas=false
pill.onpointerdown=e=>{
  if(e.button!==0||e.target.closest('button'))return
  dragId=e.pointerId;sx=e.screenX;sy=e.screenY;moved=false;onCanvas=e.target===c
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
  const toggle=!moved&&e.type==='pointerup'&&onCanvas
  if(pill.hasPointerCapture(dragId))pill.releasePointerCapture(dragId)
  dragId=null;moved=false;onCanvas=false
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

function caption(t,cls=''){
  clearTimeout(timer)
  const el=$('#caption')
  el.className=cls
  if(t){
    const span=document.createElement('span')
    span.textContent=t
    el.replaceChildren(span)
    timer=setTimeout(()=>{el.replaceChildren();el.className=''},cls==='alert'?8000:5000)
  }else el.replaceChildren()
}
function release(){seq++;listening=false;$('main').classList.remove('listening');stream?.getTracks().forEach(t=>t.stop());ac?.close();ac=null;stream=null}
async function listen(mic){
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
    w.port.onmessage=({data})=>{
      if(seq!==id)return
      for(const x of data)level=Math.max(level,Math.min(1,Math.abs(x)/5500))
      desk.action('pcm',data)
    }
    ac.createMediaStreamSource(s).connect(w).connect(ac.destination)
    await ac.resume()
    if(seq===id){
      listening=true
      $('main').classList.add('listening')
      $('#dot').className='on'
      $('#label span').textContent='正在监听'
      caption('已启用真实控制 · 连按两次 Esc 停止任务')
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
  const cls=k==='partial'?'partial':k==='final'?'final':k==='alert'?'alert':k==='step'?(t?.startsWith('✓')?'step done':'step'):''
  caption(t,cls)
})
desk.profile().then(p=>{
  $('#label small').textContent=formatModel(p.model)
  if(!p.voice||(p.model==='deepseek-flash'&&!p.brain))caption('首次使用 · 点击齿轮配置密钥')
})
