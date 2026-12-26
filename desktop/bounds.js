function fit(x,y,area){
  const clamp=(n,start,size,extent)=>Math.max(start,Math.min(Math.round(n),start+size-extent))
  return {x:clamp(x,area.x,area.width,424),y:clamp(y,area.y,area.height,144),width:424,height:144}
}
module.exports={fit}
