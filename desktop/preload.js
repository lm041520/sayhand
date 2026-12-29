const {ipcRenderer:i,contextBridge}=require('electron')
contextBridge.exposeInMainWorld('desk',{
 action:(k,v)=>i.send('action',k,v),
 account:k=>i.invoke('account',k),
 profile:()=>i.invoke('profile'),
 save:v=>i.invoke('save',v),
 probe:(op,v)=>i.invoke('probe',op,v),
 on:f=>i.on('update',(_,k,v)=>f(k,v))
})
