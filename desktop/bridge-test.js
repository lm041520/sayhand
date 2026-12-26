const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const dir=path.join(__dirname,'bin','offline')
fs.cpSync(path.resolve(__dirname,'../defaults'),dir,{recursive:true})
const file=path.join(dir,'settings.toml')
fs.writeFileSync(file,fs.readFileSync(file,'utf8').replace('https://api.deepseek.com','http://127.0.0.1:1').replace('quick = true','quick = false'))
const p=require('node:child_process').spawn(path.join(__dirname,'bin','sayhand.exe'),['run','--config',file,'--provider','deepseek','--start','--once','12'],{
 cwd:dir,windowsHide:true,env:{...process.env,DEEPSEEK_API_KEY:'offline',SAYHAND_DESKTOP_PIPE:'1'}})
let ready=false,got=false
p.stderr.pipe(process.stderr)
require('node:readline').createInterface({input:p.stdout}).on('line',line=>{
 if(line==='@desktop-ready'){
   ready=true
   p.stdin.write('{"prepare":true}\n')
   p.stdin.write(JSON.stringify('停止')+'\n')
 }
 if(line.includes('输入：停止')){got=true;p.stdin.end()}
})
p.on('exit',code=>{assert.equal(code,0);assert.ok(ready&&got);console.log('Desktop ready, recognized command, graceful EOF: OK')})
