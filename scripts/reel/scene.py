"""Time in seconds, world units in eighths of the frame width. Y points up."""
from math import sin, cos, pi, exp, sqrt
import numpy as np
from art import rect, CHAPTERS, DARK, BLUE, ORANGE, WHITE, PINK, YELLOW, MINT

def rgb(color):
    return tuple(bytes.fromhex(color[1:])[i]/255 for i in range(3))

def step(t):
    u=min(max(0,t),1)
    return u*u*(3-2*u)

def pop(t):
    return 0 if t<=0 else 1-exp(-7*t)*cos(10*t)

def angles(x=0,y=0,z=0):
    a,b,c,d,e,f=cos(x),sin(x),cos(y),sin(y),cos(z),sin(z)
    return np.array([[e,-f,0],[f,e,0],[0,0,1]]) @ [[c,0,d],[0,1,0],[-d,0,c]] @ [[1,0,0],[0,a,-b],[0,b,a]]

class Group:
    def __init__(self,center,rot=(0,0,0),scale=1,parent=None):
        self.o=np.array(center)
        self.r=angles(*rot)
        self.s=scale
        if parent:
            self.o=parent.o+parent.r @ self.o*parent.s
            self.r=parent.r @ self.r
            self.s*=parent.s

    def part(self,xyz,size,color,r=.08,bevel=.04,face=None,shine=.57,rot=(0,0,0),shadow=True):
        if self.s<.002: return
        center=self.o+self.s*(self.r @ xyz)
        rad=min(r,size[0]/2,size[1]/2)
        lip=min(bevel,size[2]/2,rad)
        half=np.array(size)*self.s*.5
        parts.append([*center,lip*self.s,*half,rad*self.s,
                      *[v for axis in (self.r @ angles(*rot)).T for v in (*axis,0)],
                      *rgb(color),shine,*rect.get(face,(0,0,0,0)),
                      np.linalg.norm(half),0,int(shadow),0])

    def ball(self,xyz,d,c,shine=1):
        self.part(xyz,(d,d,d),c,d/2,d/2,shine=shine)

def gallery(t):
    spread=pop((t-.05)/1.13)
    g=Group((0,2.1+.2*spread,0),(-.075,.35-.48*spread+.08*sin(t*2),.025*sin(t*2)))
    for i in range(6):
        k=(i+2)%6
        x,y=k%3-1,.5-k//3
        flight=step((t-2.46-.035*i)/.38)
        dx=2.31*x*spread
        dy=2.02*y*spread+flight*(6 if y>0 else -6)
        z=(2.5-i)*.32*(1-spread)+.04*sin(i+t*4)
        if i==0:
            select=pop((t-1.54)/.88)
            z+=select*.48
            dy-=flight*(6+y*2.02)
            dx*=1-flight
        s=(1+.68*(1-spread))*(1+(.05*select+1.18*flight if i==0 else 0))
        b=Group((dx,dy,z),(0,-.1*x*spread,.025*sin(i+t*3)),s,g)
        b.part((0,0,0),(2.16,1.74,.25),DARK,.14,.065)
        b.part((0,-.10,.125),(2.045,1.36,.035),PINK,.078,.012,'album'+str(i),.18,shadow=False)
        for j,hue in enumerate([PINK,YELLOW,MINT]):
            b.ball((-.91+.109*j,.708,.126),.067,hue,.35)

def player(t,mode):
    into=pop(t/.88)
    out=step((t-2.61)/.42) if mode!=1 else 0
    yaw=(.41-.58*into+.29*step((t-.95)/2)) if mode==1 else (.12-.24*step(t/3))
    if mode==5: yaw=-.18+.26*step(t/2)
    g=Group((0,2.27+.07*sin(t*2.1)+(.15*(1-into) if mode==1 else 0),0),
            (-.095,yaw,.018*cos(t*2)),(1-.17*(1-into) if mode==1 else 1)*max(0,1-out))
    g.part((0,0,0),(5.53,4.39,.43),DARK,.35,.105)
    g.part((0,.01,.201),(5.34,4.19,.15),WHITE,.27,.053,'player',.18)
    g.part((-1.415,.037,.38),(2.06,2.06,.204),DARK,1.03,.06,'disc',.68,
           (0,0,-(t+3*mode)*2.0944+.46))
    shift=1.56
    if mode==1: shift*=pop((t-.91)/.75)
    if mode==5: shift*=1-pop((t-.48)/.9)
    # The right edge visibly breaks the frame until the patch.
    g.part((shift,-1.405,.41),(3.19,.86,.32),PINK,.43,.092,'play',.5)
    if mode==2:
        angle=-.219-.28*(1-into)
        pin=Group((shift+1.075,-1.37,.56),(0,0,angle),1,g)
        lift=4.4*(1-step((t-.04)/.47))+.18*sin(23*(t-.51))*exp(-6*max(0,t-.51))*(t>.51)
        pin.part((0,lift+.75,.14),(.103,1.63,.103),'#cbced7',.05,.05,shine=1.2,rot=(.18,0,0))
        pin.ball((0,lift+1.63,.3),.86,'#ff143f',1.18)
        note=Group((-.31,.78,.95),(.01,-.045,-.04),pop((t-.58)/.83),g)
        note.part((0,0,0),(5.37,1.25,.26),DARK,.23,.055)
        note.part((0,0,.12),(5.26,1.16,.097),WHITE,.18,.036,'note',.24)
    if mode==5:
        s=pop((t-1.34)/.85)
        badge=Group((.35,.27,.82),(0,-.06,.11),s,g)
        badge.part((0,0,0),(4.65,1.2,.28),'#006e55',.31,.09)
        badge.part((0,.02,.125),(4.54,1.10,.145),'#10ba80',.27,.065,'approved',.54)

def context(t):
    g=Group((0,2.45+.035*cos(4*t),0),(-.11,.29-.54*step(t/3),-.032))
    for i,c in enumerate([MINT,YELLOW,'#ff99d9']):
        a=pop((t-.125*i)/.95)
        b=step((t-2.55-.07*i)/.36)
        card=Group(((1-a)*(-7 if i!=1 else 7)+8*b,1.51*(1-i),.185*(1-i)),
                   (0,(1-a)*.8,.025*(1-i)),1,g)
        card.part((0,0,-.07),(5.95,1.34,.35),c,.175,.067)
        card.part((0,0,.066),(5.91,1.32,.23),'#19191f',.163,.058,'source'+str(i),.42)

def bot(t):
    appear=pop((t+.017)/.89)
    leave=step((t-2.63)/.39)
    g=Group((0,2.38-.58*(1-appear)-.4*leave,0),(-.09,.36*sin(t*2.2)*exp(-.46*t),-.027*sin(t*3)),max(.001,appear*(1-leave)))
    nod=.2*exp(-4*(t-1.95))*sin(14*(t-1.95)) if t>1.95 else 0
    head=Group((0,.72+.09*sin(t*4),0),(nod,.18*sin(3*t),.07*cos(3*t)),1,g)
    head.part((0,0,0),(3.65,2.17,1.74),WHITE,.78,.46,shine=.87)
    head.part((0,-.025,.685),(3.25,1.85,.58),DARK,.76,.285,shine=.85)
    head.part((0,1.27,.05),(.095,.66,.095),DARK,.047,.047)
    head.ball((0,1.64,.05),.39,PINK)
    for sign in [-1,1]:
        head.part((1.81*sign,0,0),(.48,1.1,1.03),PINK,.24,.22,shine=.91)
        blink=exp(-((t-1.69)/.064)**2)
        head.part((.617*sign+.095*sin(t*4),.027,.991),(.295,.63-.53*blink,.09),MINT,.146,.04,shine=.24)
    head.part((0,-.41,.989),(.319,.097,.075),MINT,.048,.03,shine=.2)
    board=Group((0,-1.22+(.1*sin(t*3)),-.1+1.12*pop((t-.24)/.86)),(.02,-.06,0),1,g)
    board.part((0,0,0),(5.12,1.65,.35),'#272732',.22,.085,'patch',.38)
    for sign in [-1,1]:
        board.ball((sign*2.65,.025,.06),.62,WHITE)

def end(t):
    a=pop(t/1.32)
    yaw=-1.15+1.79*a-1.11*step((t-.8)/2.9)
    g=Group((0,2.19+.09*sin(t*2.4),0),(-.07-.14*sin(t),yaw,.08-.13*step(t/3)))
    for i,c in reversed(list(enumerate([WHITE,DARK,YELLOW,BLUE,MINT,DARK]))):
        delay=pop((t-i*.048)/1.08)
        z=(2.5-i)*(.345+.08*(1+sin(2*t)))
        g.part(((1-delay)*(-1)**i*5.6,0,z),(3.62,3.62,.328),c,.72,.12,'mark' if i==0 else None,.68)

def frame(time):
    global parts
    parts=[]
    index=min(6,int(time//3))
    t=time-3*index
    if index==0: gallery(t)
    if index in (1,2,5): player(t,index)
    if index==3: context(t)
    if index==4: bot(t)
    if index==6: end(t)
    color=rgb(CHAPTERS[index][0])
    prev=rgb(CHAPTERS[max(0,index-1)][0])
    curve=step((t+.09)/.43) if index else 1
    slide=40*(1-pop(t/.86)) if index else 0
    fade=step((t+.01)/.19) if index else 1
    if index!=6: fade*=step((3-t)/.14)
    header=[len(parts),0,0,0,*color,curve*1.22-.16,*prev,fade,index*144,1030+355*index,0,slide]
    return np.asarray(header,dtype='f').tobytes()+np.asarray(parts,dtype='f').tobytes()

