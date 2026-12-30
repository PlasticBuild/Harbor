function move(direction) {
  const active=document.activeElement;
  if (direction==="ok") return false;
  if (active && active.matches('input,textarea,select,[contenteditable=true],video,[role=slider]')) return false;
  const dx=direction==="right"?1:direction==="left"?-1:0;
  const dy=direction==="down"?1:direction==="up"?-1:0;
  const r=active && active!==document.body ? active.getBoundingClientRect() : null;
  const cx=r?r.x+r.width/2:0, cy=r?r.y+r.height/2:0;
  let best=null, score=Infinity;
  const candidates=document.querySelectorAll('a[href],button,input,select,textarea,[role=button],[role=link],[tabindex]');
  for (let i=0;i<Math.min(1600,candidates.length);i++) {
    const el=candidates[i];
    if (el===active || el.matches(':disabled,[aria-disabled=true],[tabindex="-1"]')) continue;
    const b=el.getBoundingClientRect();
    if (b.width<4 || b.height<4 || b.bottom < -innerHeight || b.top > innerHeight*2) continue;
    const x=b.x+b.width/2, y=b.y+b.height/2;
    const along=(x-cx)*dx+(y-cy)*dy, cross=Math.abs((x-cx)*dy-(y-cy)*dx);
    if (r && along<2) continue;
    if (!r && (y<0 || y>innerHeight || x<0 || x>innerWidth)) continue;
    const cost=r?along+cross*3+cross*cross/(along+1):y*5+x;
    if (cost>=score) continue;
    const style=getComputedStyle(el);
    if (style.visibility!=="visible" || style.opacity==="0") continue;
    if (x>=0 && x<innerWidth && y>=0 && y<innerHeight && !el.contains(document.elementFromPoint(x,y))) continue;
    score=cost;best=el;
  }
  if (!best) return false;
  best.focus({preventScroll:true});
  if (document.activeElement!==best) return false;
  best.scrollIntoView({block:"nearest",inline:"nearest",behavior:"instant"});
  const before=best.style.outline;
  best.style.outline="4px solid #56f4cc";
  best.addEventListener("blur",()=>{best.style.outline=before},{once:true});
  return true;
}
