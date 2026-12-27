function fit(x,y,area){
  const clamp=(n,start,size,extent)=>Math.max(start,Math.min(Math.round(n),start+size-extent))
  return {x:clamp(x,area.x,area.width,436),y:clamp(y,area.y,area.height,172),width:436,height:172}
}
module.exports={fit}
