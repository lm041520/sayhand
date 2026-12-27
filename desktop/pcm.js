class PCM extends AudioWorkletProcessor{
 constructor(){
   super()
   this.buf=new Int16Array(640)
   this.i=0
   this.gate=0
   this.hold=0
   this.port.onmessage=({data})=>{
     if(typeof data?.gate==='number')this.gate=Math.max(0,Math.min(0.1,data.gate))
   }
 }
 process(inputs){
   for(const x of inputs[0]?.[0]||[]){
     this.buf[this.i++]=Math.max(-1,Math.min(1,x))*32767
     if(this.i===640){
       let out=this.buf
       if(this.gate>0){
         let sum=0
         for(let k=0;k<640;k++){const v=out[k]/32768;sum+=v*v}
         const rms=Math.sqrt(sum/640)
         if(rms>=this.gate)this.hold=6
         else if(this.hold>0)this.hold--
         else for(let k=0;k<640;k++)out[k]=(out[k]*0.03)|0
       }
       this.port.postMessage(out,[out.buffer])
       this.buf=new Int16Array(640);this.i=0
     }
   }
   return true
 }
}
registerProcessor('pcm',PCM)
