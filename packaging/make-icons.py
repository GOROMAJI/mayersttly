"""Deterministic Mayersttly line icons and Windows ICO from native vector shapes.
Run with Pillow installed. This draws icons; it does not edit raster artwork.
"""
from pathlib import Path
from PIL import Image, ImageDraw
import json

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'assets'/'ui'; OUT.mkdir(exist_ok=True)
# L = polyline, C = circle, R = rounded rectangle. Coordinates in a 24px grid.
icons={
 'back':[('L',[(14,5),(7,12),(14,19)]),('L',[(7,12),(20,12)])],
 'forward':[('L',[(10,5),(17,12),(10,19)]),('L',[(4,12),(17,12)])],
 'refresh':[('L',[(19,9),(16,5),(9,4),(4,9),(4,15),(9,20),(16,19),(20,15)]),('L',[(20,4),(20,10),(14,10)])],
 'home':[('L',[(3,11),(12,4),(21,11)]),('L',[(5,10),(5,20),(10,20),(10,14),(14,14),(14,20),(19,20),(19,10)])],
 'plus':[('L',[(5,12),(19,12)]),('L',[(12,5),(12,19)])],
 'history':[('C',(5,4,21,20)),('L',[(12,7),(12,12),(16,14)]),('L',[(3,5),(3,11),(8,11)])],
 'bookmark':[('L',[(6,4),(18,4),(18,21),(12,17),(6,21),(6,4)])],
 'star':[('L',[(12,3),(15,9),(22,10),(17,15),(18,22),(12,18),(6,22),(7,15),(2,10),(9,9),(12,3)])],
 'download':[('L',[(12,3),(12,15)]),('L',[(7,10),(12,15),(17,10)]),('L',[(4,16),(4,21),(20,21),(20,16)])],
 'settings':[('L',[(3,6),(21,6)]),('L',[(3,12),(21,12)]),('L',[(3,18),(21,18)]),('C',(6,3,12,9)),('C',(13,9,19,15)),('C',(5,15,11,21))],
 'menu':[('L',[(4,6),(20,6)]),('L',[(4,12),(16,12)]),('L',[(4,18),(20,18)])],
 'search':[('C',(3,3,17,17)),('L',[(15,15),(21,21)])],
 'palette':[('R',(3,3,21,21)),('L',[(3,14),(10,8),(16,14),(21,9)]),('C',(6,5,8,7))],
 'tab':[('R',(3,4,21,20)),('L',[(3,9),(21,9)]),('L',[(7,6),(9,6)])],
 'data':[('L',[(4,6),(12,2),(20,6),(20,18),(12,22),(4,18),(4,6),(12,10),(20,6)]),('L',[(12,10),(12,22)])],
 'info':[('C',(3,3,21,21)),('L',[(12,11),(12,17)]),('L',[(12,7),(12,7.3)])],
 'shield':[('L',[(12,2),(21,6),(20,14),(17,19),(12,22),(7,19),(4,14),(3,6),(12,2)]),('L',[(8,12),(11,15),(17,9)])],
 'key':[('C',(3,3,13,13)),('L',[(12,12),(21,21),(21,16)]),('L',[(17,17),(20,14)])],
 'close':[('L',[(6,6),(18,18)]),('L',[(18,6),(6,18)])],
}
def svg(shapes):
 bits=[]
 for kind,p in shapes:
  if kind=='L':bits.append('<polyline points="'+' '.join(f'{x},{y}' for x,y in p)+'"/>')
  elif kind=='C':bits.append(f'<ellipse cx="{(p[0]+p[2])/2}" cy="{(p[1]+p[3])/2}" rx="{(p[2]-p[0])/2}" ry="{(p[3]-p[1])/2}"/>')
  else:bits.append(f'<rect x="{p[0]}" y="{p[1]}" width="{p[2]-p[0]}" height="{p[3]-p[1]}" rx="3"/>')
 return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'+''.join(bits)+'</svg>'
for name,shapes in icons.items():
 (OUT/f'{name}.svg').write_text(svg(shapes),encoding='utf-8')
 for theme,color in [('dark','#eeeae3'),('light','#34323e'),('accent','#d593a5'),('muted','#85838e')]:
  for scale in [1,2]:
   size=20*scale;factor=size*4/24
   im=Image.new('RGBA',(size*4,size*4));d=ImageDraw.Draw(im);width=round(1.7*factor)
   for kind,p in shapes:
    if kind=='L':
     pts=[(round(x*factor),round(y*factor)) for x,y in p];d.line(pts,fill=color,width=width,joint='curve')
     for x,y in pts:d.ellipse((x-width/2,y-width/2,x+width/2,y+width/2),fill=color)
    else:
     box=tuple(round(x*factor) for x in p)
     if kind=='C':d.ellipse(box,outline=color,width=width)
     else:d.rounded_rectangle(box,radius=round(3*factor),outline=color,width=width)
   im.resize((size,size),Image.Resampling.LANCZOS).save(OUT/f'{name}-{theme}-{scale}.png')
# A dark tile keeps the ivory mask legible on both light and dark desktops.
im=Image.new('RGBA',(1024,1024));d=ImageDraw.Draw(im)
d.rounded_rectangle((24,24,1000,1000),radius=220,fill='#14141d',outline='#695260',width=12)
d.rounded_rectangle((44,44,980,980),radius=200,outline='#b67d91',width=4)
def poly(points,color):d.polygon([(x*10.4+96,y*10.4+138) for x,y in points],fill=color)
poly([(23,5),(57,5),(70,18),(70,44),(58,65),(22,65),(10,44),(10,18)],'#eeeae3')
for p in [[(20,26),(38,28),(38,37),(27,37),(20,32)],[(60,26),(42,28),(42,37),(53,37),(60,32)],[(31,49),(49,49),(49,54),(31,54)]]:poly(p,'#14141d')
im.save(ROOT/'assets'/'mayersttly.png')
for size in [32,64]:im.resize((size,size),Image.Resampling.LANCZOS).save(ROOT/'assets'/f'mayersttly-{size}.png')
im.save(ROOT/'assets'/'mayersttly.ico',sizes=[(16,16),(20,20),(24,24),(32,32),(40,40),(48,48),(64,64),(128,128),(256,256)])
for name in ['cefsimple.ico','small.ico']:(ROOT/'examples/cefsimple/resources/win'/name).write_bytes((ROOT/'assets/mayersttly.ico').read_bytes())
(OUT/'README.md').write_text('# Mayersttly icons\n\nOriginal project line-icon set, 24-unit grid, 1.7-unit stroke. SVG sources and generated 1x/2x PNGs. Rebuild with packaging/make-icons.py (Pillow).\n',encoding='utf-8')
print(f'Generated {len(icons)} original icons and multi-resolution Windows ICO')
