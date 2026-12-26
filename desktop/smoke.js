const {app,BrowserWindow}=require('electron')
const fs=require('fs'),path=require('path')
require('./index')
const wait=ms=>new Promise(r=>setTimeout(r,ms))
app.whenReady().then(async()=>{
 const orb=BrowserWindow.getAllWindows()[0]
 const errors=[]
 app.on('web-contents-created',(_,wc)=>wc.on('console-message',(_,d)=>{if(d.level==='error')errors.push(d.message)}))
 await wait(2300)
 const run=(w,s)=>w.webContents.executeJavaScript(s)
 await run(orb,"document.querySelector('#gear').click()")
 await wait(1700)
 const win=BrowserWindow.getAllWindows().find(w=>w!==orb)
 for(const [w,n] of [[orb,'orb'],[win,'settings']]){
   const img=await w.webContents.capturePage()
   fs.writeFileSync(path.join(__dirname,'bin',n+'.png'),img.toPNG())
 }
 for(let i=0;i<3;i++){
   if(!await run(win,"document.querySelectorAll('aside button')["+i+"].click(); !document.querySelectorAll('section')["+i+"].hidden"))throw Error('tab')
 }
 await run(win,"document.querySelector('aside button').click()")
 for(let i=0;i<40&&await run(win,"document.querySelector('#save').disabled");i++)await wait(500)
 const layout=await run(win,"(()=>{const p=document.querySelector('#providers');return [p.scrollHeight,p.clientHeight,document.querySelector('#model').options.length,document.querySelector('#signed').textContent]})()")
 await wait(600); const modelView=await win.webContents.capturePage()
 fs.writeFileSync(path.join(__dirname,'bin','models.png'),modelView.toPNG())
 const policyTest=await run(win,`(()=>{
   const el=id=>document.getElementById(id)
   const choose=(id,value)=>{el(id).value=value;el(id).dispatchEvent(new Event('change'))}
   choose('mode','high')
   if(!el('advanced').hidden)return false
   choose('mode','auto')
   el('advanced').click()
   choose('max','low')
   choose('min','medium')
   return !el('limits').hidden&&el('max').value==='medium'
 })()`)
 if(!policyTest)throw Error('policy controls')
 const audio=await run(orb,"(async()=>{let ac=new AudioContext({sampleRate:16000});await ac.audioWorklet.addModule('pcm.js');let w=new AudioWorkletNode(ac,'pcm'),o=ac.createOscillator();o.connect(w).connect(ac.destination);o.start();await ac.resume();let n=await new Promise(r=>{w.port.onmessage=e=>r(e.data.byteLength);setTimeout(()=>r(0),3000)});await ac.close();return n})()")
 fs.writeFileSync(path.join(__dirname,'bin','smoke.json'),JSON.stringify({audio,errors,layout,policyTest}))
 app.quit()
}).catch(e=>{fs.writeFileSync(path.join(__dirname,'bin','smoke.json'),String(e));app.quit()})

