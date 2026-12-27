function fit(x,y,area){
  const clamp=(n,start,size,extent)=>Math.max(start,Math.min(Math.round(n),start+size-extent))
  return {x:clamp(x,area.x,area.width,452),y:clamp(y,area.y,area.height,214),width:452,height:214}
}
module.exports={fit}
