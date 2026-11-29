#!/usr/bin/env python3
"""Build a page that loads the prototype in iframes at exact sizes and prints key, display, overflow and scroll measurements.

Usage: measure.py <prototype.html> <scratch-dir> [keys]
Then:  chrome --headless=new --disable-gpu --allow-file-access-from-files --window-size=1200,900 \
         --virtual-time-budget=20000 --dump-dom file://<scratch-dir>/measure.html | sed -n '/<pre id="out">/,/<\\/pre>/p' | sed 's/<[^>]*>//g'
Edit SIZES for the app. Selectors assume .key buttons, .calc-display, #result and .page-content.
"""
import sys, pathlib
SIZES = [("iPhone", 393, 852), ("iPhone landscape", 852, 393), ("iPhone SE", 320, 568), ("iPad mini", 744, 1133),
         ("iPad 11", 834, 1194), ("iPad 13", 1032, 1376), ("Minimum window", 320, 480), ("Below minimum", 320, 380),
         ("Square", 400, 400), ("Wide short", 700, 420), ("Tall narrow", 300, 700)]
proto = pathlib.Path(sys.argv[1]).resolve(); scratch = pathlib.Path(sys.argv[2]); keys = sys.argv[3] if len(sys.argv) > 3 else "999999999999999"
frames = ''.join(f'<iframe data-n="{n}" data-w="{w}" data-h="{h}" src="file://{proto}?dark=0&keys={keys}" style="border:0;width:{w}px;height:{h}px"></iframe>' for n, w, h in SIZES)
script = """<script>setTimeout(()=>{const o=[];
for(const f of document.querySelectorAll('iframe')){const d=f.contentDocument,w=f.contentWindow;
 const ks=[...d.querySelectorAll('.key')].map(k=>k.getBoundingClientRect());
 const minH=Math.min(...ks.map(r=>r.height)),minW=Math.min(...ks.map(r=>r.width));
 const pc=d.querySelector('.page-content'),disp=d.querySelector('.calc-display').getBoundingClientRect(),res=d.querySelector('#result');
 const fs=parseFloat(w.getComputedStyle(res).fontSize);
 o.push(f.dataset.n+' ('+f.dataset.w+'x'+f.dataset.h+') | key min '+minW.toFixed(0)+'x'+minH.toFixed(0)+' | display '+disp.width.toFixed(0)+'x'+disp.height.toFixed(0)+' | result '+fs.toFixed(0)+'px fits='+(res.scrollWidth<=res.clientWidth)+' | page scrolls='+(pc.scrollHeight>pc.clientHeight+1)+' | keys>=44px='+(minH>=44&&minW>=44));}
document.body.insertAdjacentHTML('beforeend','<pre id="out">'+o.join('\\n')+'</pre>');},4000);</script>"""
(scratch / 'measure.html').write_text('<!doctype html><body style="margin:0">' + frames + script + '</body>')
print(scratch / 'measure.html')
