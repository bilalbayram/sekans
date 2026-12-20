"""A little six-beat loop for electric keys, bass, plucked glass and percussion."""
import wave
import numpy as np

RATE=48000

def score(path):
    rng=np.random.default_rng(7761)
    mix=np.zeros((21*RATE,2))
    def place(at,signal,level,pan=0):
        start=round(at*RATE)
        n=min(len(signal),len(mix)-start)
        if n>0:
            mix[start:start+n]+=signal[:n,None]*level*np.sqrt([1-pan,1+pan])

    def time(duration):
        return np.arange(round(duration*RATE))/RATE

    def tone(at,note,length,vol,pan=0,kind='keys'):
        t=time(length)
        a=2*np.pi*440*2**((note-69)/12)*t
        if kind=='keys':
            wavelet=np.sin(a+.67*np.sin(2.007*a)*np.exp(-8*t))+.16*np.sin(2.01*a)
            env=np.exp(-2*t/length)
        elif kind=='bass':
            wavelet=np.sin(a+.2*np.sin(a))+.22*np.sin(2*a)+.075*np.sin(3*a)
            env=np.exp(-1.4*t/length)
        else:
            wavelet=np.sin(a)+.4*np.sin(2.002*a)*np.exp(-13*t)+.21*np.sin(3.99*a)*np.exp(-28*t)
            env=np.exp(-5*t/length)
        samples=wavelet*env*np.minimum(1,t*240)*np.minimum(1,(length-t)*36)
        place(at,samples,vol,pan)
        if kind!='bass':
            for j in range(1,4):
                place(at+.144*j,samples,vol*.23**j,(-1)**j*.64)

    def brush(at,duration,vol,pan=0,reverse=False):
        t=time(duration)
        n=rng.normal(size=len(t))
        hp=np.diff(n,prepend=0)
        v=np.convolve(hp,np.ones(4)/4,mode='same')
        curve=np.exp(-6*t/duration)
        place(at,v*(curve[::-1] if reverse else curve),vol,pan)

    def tick(at,freq,vol,pan=0):
        t=time(.105)
        place(at,vol*np.sin(2*np.pi*freq*t*(1+.56*np.exp(-46*t)))*np.exp(-62*t),1,pan)
        brush(at,.056,vol*.9,pan)

    chords=[
        (38,[53,57,60,64], [76,81,79,76]),
        (43,[53,59,64,69], [74,76,79,71]),
        (36,[52,55,59,62], [79,83,81,76]),
        (41,[52,57,60,67], [72,76,79,81]),
        (38,[53,57,60,64], [81,76,72,74]),
        (43,[53,59,64,69], [71,74,79,83]),
        (36,[52,55,59,62], [76,79,83,86])]
    for i,(bass,chord,melody) in enumerate(chords):
        start=i*3
        for beat in range(6 if i<6 else 3):
            at=start+.5*beat
            if beat in (0,3,5):
                t=time(.34)
                place(at,np.sin(2*np.pi*(53*t+1.86*(1-np.exp(-51*t))))*np.exp(-15*t),.31)
            if beat in (1,4):
                brush(at,.22,.24,.09)
                tick(at,380,.062,.06)
            brush(at,.078,.045,-.33)
            brush(at+.272,.13,.092,.37)
        for delay,duration,shift in [(0,.77,0),(.78,.30,12),(1.5,.44,7),(2.27,.32,12),(2.74,.24,7)]:
            if i==6 and delay>0: break
            tone(start+delay,bass+shift,1.94 if i==6 else duration,.22,0,'bass')
        for delay,length,amp in [(0,1.22,.085),(1.27,.31,.068),(1.77,.67,.073),(2.5,.44,.049)]:
            if i==6 and delay>0: break
            for k,note in enumerate(chord):
                tone(start+delay+.011*k,note,2.5 if i==6 else length,amp,-.4+.22*k)
        for j,note in enumerate(melody):
            offsets=[.27,.77,1.5,2.28] if i%2==0 else [.01,.51,1.27,2.02]
            if i==6: offsets=[0,.15,.3,.54]
            tone(start+offsets[j],note,1.74 if i==6 else .72,.12,.29*(-1)**j,'glass')
        if i<6: brush(start+2.68,.317,.14,-.19,True)
    for at in [.14,.205,.269,3.97,6.51,6.72,9.16,9.285,9.41,12.29,13.69,15.69,16.54,18.28]:
        tick(at,rng.uniform(610,1170),.15,rng.uniform(-.45,.45))
    for j,note in enumerate([79,83,86]):
        tone(16.51+.104*j,note,1,.113,.2,'glass')
    mix*=np.minimum(1,np.arange(len(mix))[::-1,None]/(RATE*.72))
    mix=np.tanh(1.23*mix)
    with wave.open(str(path),'wb') as out:
        out.setparams((2,2,RATE,0,'NONE','none'))
        out.writeframes((mix*(28500/np.max(abs(mix)))).astype('<i2').tobytes())

