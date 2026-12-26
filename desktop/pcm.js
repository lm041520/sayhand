class PCM extends AudioWorkletProcessor{
 constructor(){super();this.buf=new Int16Array(1600);this.i=0}
 process(inputs){
   for(const x of inputs[0]?.[0]||[]){
     this.buf[this.i++]=Math.max(-1,Math.min(1,x))*32767
     if(this.i===1600){
       this.port.postMessage(this.buf,[this.buf.buffer])
       this.buf=new Int16Array(1600);this.i=0
     }
   }
   return true
 }
}
registerProcessor('pcm',PCM)
