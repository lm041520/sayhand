const {execFile}=require('node:child_process')
const path=require('node:path')
const commands={status:['desktop-account'],login:['login'],models:['models'],logout:['logout']}

function parse(text){
  return text.split(/\r?\n/).map(l=>l.match(/^[ *] ([\w.:-]+)  (.*)$/)).filter(Boolean)
    .map(([,id,name])=>({id,name:name||id}))
}

function parseProxyRule(rule){
  for(const part of String(rule||'').split(';')){
    if(/^DIRECT$/i.test(part.trim()))return ''
    const m=part.trim().match(/^(PROXY|HTTPS)\s+([^\s;]+)$/i)
    if(m)return (m[1].toUpperCase()==='HTTPS'?'https://':'http://')+m[2]
  }
  return ''
}

function isDirectHost(hostname){
  return hostname==='api.deepseek.com'||hostname.endsWith('.deepseek.com')||hostname.endsWith('.cn')||hostname.endsWith('.volces.com')||hostname.endsWith('.bytedance.com')
}

async function envWithProxy(url,base=process.env,resolve=u=>require('electron').session.defaultSession.resolveProxy(u)){
  const env={...base}
  if(env.HTTPS_PROXY||env.https_proxy||env.ALL_PROXY||env.all_proxy)return env
  try{
    const host=new URL(url).hostname
    if(isDirectHost(host)){
      env.SAYHAND_API_ROUTE='DIRECT'
      return env
    }
    const api=await resolve(url)
    if(!api)return env
    const proxy=parseProxyRule(api)
    env.SAYHAND_API_ROUTE=proxy||'DIRECT'
    if(host==='api.openai.com'){
      const auth=await resolve('https://auth.openai.com')
      env.SAYHAND_AUTH_ROUTE=parseProxyRule(auth)||'DIRECT'
    }
    if(proxy){
      env.HTTPS_PROXY=proxy
      if(!env.HTTP_PROXY&&!env.http_proxy)env.HTTP_PROXY=proxy
      if(!env.NO_PROXY&&!env.no_proxy)env.NO_PROXY='127.0.0.1,localhost'
    }
  }catch{}
  return env
}

function friendlyError(err){
  if(err.includes('未登录'))return '请先登录 ChatGPT'
  if(err.includes('等待登录超时'))return '浏览器授权超时，请重新点击登录'
  if(err.includes('授权被拒绝')||err.includes('未授权使用订阅'))return '未完成订阅授权，请在网页中同意授权'
  if(err.includes('另一个账号'))return '检测到不同账号，请先退出当前登录后重试'
  if(err.includes('不支持在第三方程序'))return '当前 ChatGPT 账号不支持第三方订阅调用'
  if(err.includes('无法连接')||err.includes('无法获取'))return '无法连接 OpenAI，请检查网络或代理节点'
  return '请求失败，请检查授权和网络后重试'
}

async function request(exe,op){
  if(!Object.hasOwn(commands,op))throw Error('unknown action')
  const env=op==='status'?process.env:await envWithProxy('https://api.openai.com')
  return new Promise(resolve=>{
    const p=execFile(exe,commands[op],{cwd:path.dirname(exe),windowsHide:true,env,timeout:op==='login'?910000:30000},
      (error,out,err)=>{
        // Never forward the authorization URL, account email or raw stderr.
        if(op==='status')return resolve({signed:out.trim().endsWith('true')})
        if(error)return resolve({error:friendlyError(err)})
        if(op==='logout')return resolve({signed:false,notice:out.includes('未确认')?'已清除本地登录，请在 ChatGPT 设置中检查授权':'已退出'})
        resolve({signed:true,models:parse(out)})
      })
    const app=require('electron').app,abort=()=>p.kill()
    app.once('will-quit',abort)
    p.once('exit',()=>app.off('will-quit',abort))
  })
}
module.exports={parse,parseProxyRule,envWithProxy,request}
