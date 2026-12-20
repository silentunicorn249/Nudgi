from pathlib import Path
from PIL import Image,ImageOps,ImageDraw
out=Path('assets/nudgi')
for theme in ('light','dark'):
  groups=[
    ['main-focus','main-extra-work','main-break','main-paused','main-editing','main-settings'],
    ['reminder-away','reminder-takeBreak','reminder-breakActivity','reminder-breakComplete','reminder-resumePaused']]
  for idx,names in enumerate(groups,1):
    ims=[Image.open(out/f'{theme}-{n}.png').convert('RGB') for n in names]
    thumbw=400
    thumbs=[]
    for im in ims:
      scale=thumbw/im.width
      thumbs.append(im.resize((thumbw,round(im.height*scale)),Image.Resampling.LANCZOS))
    cellh=max(im.height for im in thumbs)
    sheet=Image.new('RGB',(thumbw*2+24,cellh*3+24),(220,225,220) if theme=='light' else (16,27,23))
    for i,im in enumerate(thumbs):
      x=(i%2)*(thumbw+24); y=(i//2)*(cellh+12)
      sheet.paste(im,(x,y))
    sheet.save(out/f'{theme}-review-{idx}.png')
    print(theme,idx,sheet.size)
