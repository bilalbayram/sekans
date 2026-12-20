"""Paint the album covers, device faces and titles on a 4096px texture atlas."""
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

DARK = '#111117'
WHITE = '#fff9eb'
PINK = '#ff365e'
MINT = '#61ffbc'
YELLOW = '#ffcb21'
BLUE = '#334bff'
ORANGE = '#ff5326'
CHAPTERS = [
    ('#ff603a', 'Gallery', 'See every screen at a glance.'),
    ('#ffbf12', 'Sequence', 'Spot the button sliding out of place.'),
    ('#3545df', 'Pin feedback', 'Point to the exact element.'),
    ('#ffa6c9', 'Source context', 'See which component and file to edit.'),
    ('#16ceae', 'Agent handoff', 'Your coding agent reads the pin over MCP.'),
    ('#ffcf27', 'Live review', 'Check the change and approve the screen.'),
    ('#ff4965', 'Sekans', 'Review web and iOS apps with your agent.'),
]
atlas = Image.new('RGBA', (4096,4096))
rect = {}
x, y, row = 1100, 6, 0

def tile(name,w,h,bg=None):
    global x,y,row
    if x+w>4090:
        x,y,row=1100,y+row+10,0
    assert y+h<4090, name
    rect[name]=(x,y,w,h)
    x+=w+10
    row=max(row,h)
    return Image.new('RGBA',(w,h),bg)

def save(name,im):
    atlas.paste(im,rect[name][:2])

def font(sz,weight):
    if weight=='mono':
        return ImageFont.truetype('/System/Library/Fonts/Menlo.ttc',sz,index=1)
    custom=Path.home()/'Library/Fonts'/('SF-Pro-Display-'+weight+'.otf')
    if custom.exists():
        return ImageFont.truetype(str(custom),sz)
    return ImageFont.truetype('/System/Library/Fonts/HelveticaNeue.ttc',sz,index=0 if weight=='Regular' else 1)

def label(im,xy,s,sz,color=DARK,weight='Bold',center=False,tracking=0):
    d=ImageDraw.Draw(im)
    f=font(sz,weight)
    w=f.getlength(s)+tracking*(len(s)-1)
    x,y=xy
    if center: x-=w/2
    if x < -1 or x+w>im.width+1:
        raise ValueError((s,x,w,im.width))
    if tracking:
        for letter in s:
            d.text((x,y),letter,color,f,anchor='ls')
            x+=f.getlength(letter)+tracking
    else:
        d.text((x,y),s,color,f,anchor='ls')

def logo(d,x,y,w,fg,bg):
    d.rounded_rectangle((x,y,x+w,y+w),w*.22,fg)
    d.polygon([(x+w*u,y+w*v) for u,v in [(.5,.23),(.77,.5),(.5,.77),(.23,.5)]],bg)

for i,(bg,title,caption) in enumerate(CHAPTERS):
    fg=WHITE if i==2 else DARK
    im=Image.new('RGBA',(1080,144))
    logo(ImageDraw.Draw(im),54,54,54,fg,(0,0,0,0))
    label(im,(123,101),'Sekans',61,fg,'Heavy',tracking=-1.8)
    for j,s in enumerate(['UI review for','web and iOS']):
        label(im,(1024-font(32,'Bold').getlength(s),73+35*j),s,32,fg)
    atlas.paste(im,(0,144*i))
    im=Image.new('RGBA',(1080,355))
    label(im,(55,56),f'0{i+1} / 06' if i<6 else 'QUICK START',31,fg,'mono')
    label(im,(47,181),title,134 if i!=3 else 129,fg,'Heavy',tracking=-4)
    label(im,(54,249),caption,46,fg,'Semibold',tracking=-.55)
    label(im,(55,308),'$ sekans --open' if i==6 else
          ['G   /   Gallery','[ ]   /   Previous · Next','P   /   Grab','PlayButton.tsx:24','sekans_list_pins','sekans_resolve_pin'][i],31,fg,'mono')
    atlas.paste(im,(0,1030+355*i))

for k,(bg,fg,title) in enumerate([
    ('#ffadc8','#dd283f','Lush'),('#4c40f9','#8efec0','Wave'),('#ffc90b','#ff4e1e','Solar'),
    ('#2eeec6','#2034bc','Echo'),('#ff552b','#ffdb99','Disco'),('#bbafff','#511ee6','Loop')]):
    name='album'+str(k)
    im=tile(name,512,340,bg)
    d=ImageDraw.Draw(im)
    if k in (0,5):
        for j in range(12):
            u=j*math.pi/6
            a,b=350+105*math.cos(u),177+105*math.sin(u)
            d.ellipse((a-58,b-58,a+58,b+58),fg)
        d.ellipse((263,90,437,264),fg)
        d.ellipse((300,127,400,227),YELLOW)
    elif k in (1,3):
        for j in range(-2,8):
            d.line([(a,180+32*j+50*math.sin(a*.019+j*.31)) for a in range(513)],fg,15)
    else:
        for j in range(8):
            r=250-j*30
            d.ellipse((395-r,220-r,395+r,220+r),fg if j%2==0 else bg)
    label(im,(23,112),title,116,WHITE if k==1 else DARK,'Black',tracking=-4)
    d.ellipse((26,240,99,313),WHITE)
    d.polygon([(55,260),(55,293),(81,276)],DARK)
    save(name,im)

im=tile('disc',800,800,'#141318')
d=ImageDraw.Draw(im)
for j in range(720):
    v=20+int(28*max(0,math.cos(j*math.pi/180+.8))**7)
    d.pieslice((0,0,800,800),j/2,j/2+1,(v,v,v+5))
for j in range(166,390,5):
    d.ellipse((400-j,400-j,400+j,400+j),outline='#0c0c12',width=2)
d.ellipse((240,240,560,560),PINK)
d.ellipse((261,261,539,539),outline=DARK,width=3)
label(im,(400,377),'Lush',96,WHITE,'Heavy',True,-3)
d.ellipse((382,382,418,418),DARK)
for i in range(5):
    d.ellipse((346+i*24,475,357+i*24,486),WHITE)
save('disc',im)

im=tile('player',840,660,WHITE)
d=ImageDraw.Draw(im)
label(im,(46,87),'Stereo',71,DARK,'Heavy',tracking=-2)
for i in range(3): d.ellipse((690+36*i,51,709+36*i,70),DARK)
d.line((45,119,795,119),DARK,4)
label(im,(385,270),'Lush',118,DARK,'Black',tracking=-3)
label(im,(390,335),'Side A   /   03:16',42,DARK,'Semibold')
for i in range(46):
    r=7+abs(math.sin(i*.3)*math.cos(i*.13))*53
    d.rounded_rectangle((391+8.6*i,427-r,396+8.6*i,427+r),2,PINK if i<21 else DARK)
save('player',im)

im=tile('play',580,156,PINK)
d=ImageDraw.Draw(im)
d.polygon([(164,42),(164,114),(222,78)],WHITE)
label(im,(255,109),'Play',94,WHITE,'Heavy')
save('play',im)

im=tile('note',1030,236,WHITE)
label(im,(49,80),'PIN 01',50,PINK,'mono')
label(im,(49,179),'Center the play button.',87,DARK,'Bold',tracking=-1)
save('note',im)

for i,(tag,value,col) in enumerate([('COMPONENT','<PlayButton />',MINT),('SOURCE','PlayButton.tsx:24',YELLOW),('SELECTOR','button.play', '#fda9df')]):
    name='source'+str(i)
    im=tile(name,1030,232,'#19191f')
    label(im,(50,80),tag,47,col,'mono')
    label(im,(49,178),value,81,WHITE,'mono')
    save(name,im)
im=tile('patch',1024,319,'#17171f')
label(im,(49,85),'PlayButton.tsx',63,WHITE,'mono')
label(im,(45,184),'- justify-end',73,'#ff6387','mono')
label(im,(45,273),'+ justify-center',73,MINT,'mono')
save('patch',im)

im=tile('approved',680,165,'#10ba80')
d=ImageDraw.Draw(im)
d.line([(53,84),(88,114),(143,51)],WHITE,19,joint='curve')
label(im,(172,114),'Approved',98,WHITE,'Heavy')
save('approved',im)

im=tile('mark',640,640,'#fffaf2')
d=ImageDraw.Draw(im)
d.polygon([(320,147),(493,320),(320,493),(147,320)],DARK)
save('mark',im)

