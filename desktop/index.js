const {app,BrowserWindow,ipcMain,safeStorage,session,screen,shell}=require('electron')
const fs=require('node:fs'),path=require('node:path'),{spawn}=require('node:child_process')
const asr=require('./asr')
const {fit}=require('./bounds')
const exe=path.join(__dirname,'bin','sayhand.exe')
app.setName('Sayhand')
app.setPath('userData',path.join(app.getPath('appData'),'SayhandDesktop'))
let accountBusy=false
let orb,panel,cfg,file,active,drag=null,closing=false
function pinOrb(){
  if(!orb||orb.isDestroyed())return
  if(orb.isMinimized())orb.restore()
  orb.setAlwaysOnTop(!!cfg?.top,'screen-saver',1)
}
const notify=(kind,text)=>{
  if(orb&&!orb.isDestroyed()){
    if(cfg?.top)pinOrb()
    orb.webContents.send('update',kind,text)
  }
}
const reveal=s=>s?safeStorage.decryptString(Buffer.from(s,'base64')):''
const secret=s=>safeStorage.encryptString(s).toString('base64')
function settings(){
  return {policy:cfg.policy,model:cfg.model,pause:cfg.pause,gate:Number(cfg.gate)||0,mic:cfg.mic,voice:!!(cfg.voice||process.env.DOUBAO_API_KEY),
    brain:!!(cfg.brain||process.env.DEEPSEEK_API_KEY),top:cfg.top,showProcess:cfg.showProcess!==false}
}
function windowFor(page,width,height,isOrb=false){
  const win=new BrowserWindow({width,height,frame:false,transparent:true,show:false,resizable:false,
    minimizable:!isOrb,fullscreenable:false,
    hasShadow:false,webPreferences:{preload:path.join(__dirname,'preload.js'),sandbox:true,contextIsolation:true,nodeIntegration:false}})
  win.setContentProtection(isOrb)
  win.webContents.setWindowOpenHandler(()=>({action:'deny'}))
  win.webContents.on('will-navigate',e=>e.preventDefault())
  win.loadFile(path.join(__dirname,page+'.html'))
  return win
}
function configure(){
  if(active)return notify('hint','请先结束会话，再修改配置')
  if(!panel){
    panel=windowFor('settings',820,624)
    panel.on('closed',()=>panel=null)
    panel.once('ready-to-show',()=>panel?.show())
  }else panel.show()
}
function logDesktop(msg){
  try{
    const dir=path.join(path.dirname(exe),'logs')
    fs.mkdirSync(dir,{recursive:true})
    fs.appendFileSync(path.join(dir,'desktop.log'),`${new Date().toISOString()} ${msg}\n`)
  }catch{}
}
function finish(s,msg,isAlert=false){
  if(active!==s||s.done)return
  s.done=true
  logDesktop(`finish: ${msg}`)
  clearTimeout(s.timer)
  clearTimeout(s.mergeTimer)
  clearTimeout(s.reconnTimer)
  clearInterval(s.pin)
  s.ws?.stop()
  notify('off',msg)
  if(isAlert)notify('alert',msg)
  if(s.child){
    s.child.stdin.end()
    s.fuse=setTimeout(()=>{if(s.child.exitCode===null)s.child.kill()},6000)
  }else active=null
}
const TRAILING_CONNECTOR=/([，、]|(然后|接着|再帮我|并且|顺便|还有|以及|再把|先把|打开后|进去后|之后))[。！？.,!?]*$/
function launch(){
  if(panel)return panel.show()
  if(accountBusy)return notify('hint','请先完成浏览器授权')
  if(active)return notify('hint','正在释放上一会话，请稍后再试')
  if(!settings().voice||(cfg.model==='deepseek-flash'&&!settings().brain))return configure()
  const s=active={reconnects:0,wsReady:false}
  s.pin=setInterval(()=>{if(cfg?.top)pinOrb()},900)
  const fail=m=>finish(s,m,true)
  try{
    const key=reveal(cfg.voice)||process.env.DOUBAO_API_KEY
    const brain=reveal(cfg.brain)||process.env.DEEPSEEK_API_KEY
    logDesktop(`launch: model=${cfg.model} pause=${cfg.pause} gate=${Number(cfg.gate)||0}`)
    notify('connecting','正在连接豆包')
    s.timer=setTimeout(()=>fail('连接超时，请检查网络'),25000)
    const onSpeech=(text,final)=>{
      if(s.done||!s.live||!s.child)return
      const flush=()=>{
        clearTimeout(s.mergeTimer);s.mergeTimer=null
        const full=(s.pending||'').trim();s.pending='';s.pendingSince=0;s.lastPartial=''
        if(full&&!s.done&&s.child){
          if(cfg.showProcess!==false)notify('final',full)
          s.child.stdin.write(JSON.stringify(full)+'\n')
        }
      }
      if(!final){
        const cur=(s.pending?s.pending+'，'+text:text).trim()
        if(cfg.showProcess!==false)notify('partial',cur)
        if(s.mergeTimer){
          clearTimeout(s.mergeTimer)
          if(Date.now()-s.pendingSince<2800)s.mergeTimer=setTimeout(flush,650)
          else flush()
        }
        const urgent=/^(停|停止|停下|停下来|别动|住手|取消)$/.test(cur.replace(/[，。！？、\s]/g,''))
        if(cur&&cur!==s.lastPartial&&(urgent||cur.length>=4&&Date.now()-(s.partialAt||0)>=600)){
          s.lastPartial=cur;s.partialAt=Date.now()
          s.child.stdin.write(JSON.stringify({partial:cur})+'\n')
        }else if(Date.now()-(s.prepared||0)>=500){
          s.prepared=Date.now()
          s.child.stdin.write('{"prepare":true}\n')
        }
        return
      }
      s.pending=s.pending?s.pending+'，'+text.replace(/^[，。、\s]+/,''):text
      if(!s.pendingSince)s.pendingSince=Date.now()
      const clean=text.trim()
      if(clean.length<=42&&TRAILING_CONNECTOR.test(clean)&&Date.now()-s.pendingSince<2400){
        if(cfg.showProcess!==false)notify('partial',s.pending+' …')
        clearTimeout(s.mergeTimer)
        s.mergeTimer=setTimeout(flush,420)
      }else flush()
    }
    const onWsFail=msg=>{
      if(s.done)return
      logDesktop(`asr_error: ${msg}`)
      const fatal=/401|403|429|密钥无效|拒绝连接/.test(msg)||(/服务错误/.test(msg)&&!/45000081/.test(msg))
      // Once sayhand.exe is running, transparently reconnect Doubao ASR instead of killing the active task!
      if(s.child&&!fatal&&s.reconnects<6){
        s.wsReady=false
        s.ws?.stop()
        s.reconnects++
        const delay=Math.min(1000*(1<<(s.reconnects-1)),8000)
        logDesktop(`asr_reconnect #${s.reconnects} in ${delay}ms`)
        notify('hint',`语音连接波动，正在自动重连 (${s.reconnects}/6)…`)
        clearTimeout(s.reconnTimer)
        s.reconnTimer=setTimeout(()=>{
          if(s.done||!s.child)return
          s.ws=asr.connect(key,cfg.pause,()=>{
            if(s.done)return
            s.reconnects=0
            s.wsReady=true
            logDesktop('asr_reconnected')
            notify('hint','语音连接已恢复')
          },onSpeech,onWsFail)
        },delay)
        return
      }
      fail(msg)
    }
    s.ws=asr.connect(key,cfg.pause,async()=>{
      if(s.done)return
      s.wsReady=true
      const gpt=cfg.model!=='deepseek-flash'
      const baseEnv={...process.env,SAYHAND_DESKTOP_MODEL:cfg.model,SAYHAND_DESKTOP_PIPE:'1'}
      if(gpt){
        delete baseEnv.DEEPSEEK_API_KEY
        baseEnv.SAYHAND_GPT_POLICY=cfg.policy
      }
      else baseEnv.DEEPSEEK_API_KEY=brain
      delete baseEnv.DOUBAO_API_KEY
      const env=await require('./account').envWithProxy(gpt?'https://api.openai.com':'https://api.deepseek.com',baseEnv)
      if(s.done)return
      const p=s.child=spawn(exe,['run','--provider',gpt?'openai':'deepseek','--auth',gpt?'chatgpt':'api_key','--execute','--start'],{
        windowsHide:true,cwd:path.dirname(exe),env})
      p.on('error',()=>{fail('执行器启动失败，请重新构建');if(active===s)active=null})
      p.stdin.on('error',()=>fail('已断开执行器'))
      p.stderr.resume()
      require('node:readline').createInterface({input:p.stdout}).on('line',line=>{
        if(s.done)return
        if(gpt&&/^@reasoning (none|low|medium|high)$/.test(line))notify('reasoning',line.split(' ')[1])
        if(line.startsWith('@progress ')){
          try{
            const prog=JSON.parse(line.slice(10))
            if(cfg.showProcess!==false||['confirm','paused','error'].includes(prog.stage))notify('progress',prog)
          }catch{}
          return
        }
        if(line==='@desktop-ready'){
          clearTimeout(s.timer)
          notify('listen',{mic:cfg.mic,gate:Number(cfg.gate)||0})
          s.timer=setTimeout(()=>fail('麦克风没有返回音频'),12000)
        }else if(line.startsWith('○ 会话已关闭'))fail('会话已结束')
        else if(/^(需要确认|错误|已达到费用)/.test(line))notify('alert',line.slice(0,120))
        else if(/^(◆|■|‖|！|✓|→|…)/.test(line)){
          if(cfg.showProcess!==false)notify('step',line.slice(0,110))
        }
      })
      p.on('close',()=>{
        clearTimeout(s.fuse)
        if(active===s){s.child=null;fail('执行器退出，请检查模型权限或重新登录');active=null}
        if(closing)app.quit()
      })
    },onSpeech,onWsFail)
  }catch{fail('无法读取密钥，请重新配置')}
}
if(!app.requestSingleInstanceLock())app.quit()
else app.whenReady().then(()=>{
  file=path.join(app.getPath('userData'),'profile.json')
  cfg={policy:'auto,none,high,1,1',model:'deepseek-flash',pause:500,gate:0,mic:'',top:true,showProcess:true}
  try{Object.assign(cfg,JSON.parse(fs.readFileSync(file,'utf8')))}catch{}
  session.defaultSession.setPermissionRequestHandler((wc,perm,cb,d)=>cb(
    [orb?.webContents,panel?.webContents].includes(wc)&&perm==='media'&&!d.mediaTypes?.includes('video')))
  orb=windowFor('orb',452,214,true)
  const area=screen.getPrimaryDisplay().workArea
  orb.setBounds(fit(area.x+(area.width-452)/2,area.y+area.height-234,area))
  function keepVisible(){
    if(orb.isDestroyed())return
    const b=orb.getBounds()
    orb.setBounds(fit(b.x,b.y,screen.getDisplayMatching(b).workArea))
  }
  screen.on('display-removed',keepVisible)
  screen.on('display-metrics-changed',keepVisible)
  orb.on('minimize',pinOrb)
  pinOrb()
  orb.once('ready-to-show',()=>orb.showInactive())
  orb.webContents.on('render-process-gone',()=>app.quit())
  orb.on('closed',()=>app.quit())
  app.on('second-instance',()=>orb.show())
  ipcMain.handle('account',async(e,op)=>{
    if(e.sender!==panel?.webContents||active||accountBusy)return {error:'请等待当前请求完成'}
    accountBusy=true
    try{return await require('./account').request(exe,op)}
    finally{accountBusy=false}
  })
  ipcMain.handle('profile',()=>settings())
  ipcMain.handle('save',(e,v)=>{
    if(e.sender!==panel?.webContents||active)return false
    if(accountBusy||!/^[-\w.:]+$/.test(v.model))return false
    if(!/^(auto|none|low|medium|high),(none|low|medium|high),(none|low|medium|high),[01],[01]$/.test(v.policy))return false
    const next={...cfg,policy:v.policy,model:v.model,mic:String(v.mic),pause:Math.max(300,Math.min(5000,Number(v.pause)||800)),
      gate:Math.max(0,Math.min(0.08,Number(v.gate)||0)),top:!!v.top,showProcess:v.showProcess!==false}
    for(const k of ['voice','brain']){
      if(v[k].trim())next[k]=secret(v[k].trim())
      else if(v.clear)delete next[k]
    }
    fs.writeFileSync(file,JSON.stringify(next))
    cfg=next
    pinOrb()
    notify('hint',settings().voice&&(cfg.model!=='deepseek-flash'||settings().brain)?'已保存 · 点开始即可控制桌面':'请补充密钥')
    return true
  })
  ipcMain.on('action',(e,k,data)=>{
    if(e.sender===panel?.webContents&&k==='dismiss')return panel.close()
    if(e.sender===panel?.webContents&&k==='openUrl'){
      const allowed=new Set([
        'https://console.volcengine.com/speech',
        'https://platform.deepseek.com/api_keys',
        'https://platform.deepseek.com/usage'
      ])
      if(typeof data==='string'&&allowed.has(data))shell.openExternal(data)
      return
    }
    if(e.sender!==orb.webContents)return
    if(k==='settings')configure()
    if(k==='start')launch()
    if(k==='quit')app.quit()
    if(k==='dragStart'){
      orb.setIgnoreMouseEvents(false)
      const p=screen.getCursorScreenPoint(),b=orb.getBounds()
      drag={ox:p.x-b.x,oy:p.y-b.y}
    }
    if(k==='dragMove'&&drag){
      const p=screen.getCursorScreenPoint()
      orb.setBounds(fit(p.x-drag.ox,p.y-drag.oy,screen.getDisplayNearestPoint(p).workArea))
    }
    if(k==='dragEnd')drag=null
    if(k==='pass'&&!drag)orb.setIgnoreMouseEvents(!!data,{forward:true})
    if(k==='stop'&&active)finish(active,'会话已结束')
    if(k==='failed'&&active)finish(active,'麦克风不可用，请检查权限或设备')
    if(k==='pcm'&&active&&!active.done&&active.child&&(data.byteLength===1280||data.byteLength===3200)){
      clearTimeout(active.timer)
      active.live=true
      if(active.wsReady)active.ws.push(data)
    }
  })
})
app.on('before-quit',e=>{
  if(active?.child){e.preventDefault();closing=true;finish(active,'正在退出')}
})
