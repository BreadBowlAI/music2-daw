"""Six struck and bent sounds for Two Flashes. Each starts two seconds after the last."""
import numpy as np, wave
r=48000
t=np.arange(r*2)/r
rng=np.random.default_rng(101)
def phase(f):
    return np.cumsum(f)*2*np.pi/r
def make(i):
    env=lambda s:np.exp(-t/s)
    sine=np.sin
    f=184.9972 # F#3
    curve=[1+3.74*env(.024)+.32*env(.081),1+.21*env(.037)+np.minimum(1,(t/.31)**2),1+.024*env(.04),1+5*env(.046)-.5*np.minimum(t/.21,1)**2,1+1.24*env(.035),1+2.7*env(.01)][i]
    p=phase(f*curve)
    if i in [0,1,3]:
        mod=(2.4*env(.23)+1)*sine(p*(1.999 if i!=3 else 1.495)+2.8*env(.075)*sine(p*3.035))
        z=(sine(p+mod)+.6*sine(p)+.21*sine(p*2.01))*env(.158 if i==0 else .32)
        z+=.25*sine(.5*p)*env(.21)
    if i==2:
        z=sum(a*sine(p*rat+.4*env(.06)*sine(4.02*p))*env(s) for rat,a,s in [(2,.72,.4),(2.008,.5,.64),(3.003,.32,.3),(5.21,.54,.14),(7.13,.27,.093),(11.56,.14,.06)])
    if i==4:
        z=(sine(p+.83*sine(p*3))+sine(2*p+4*env(.1)*sine(5*p)))*env(.095)
    if i==5:
        z=sine(p+3*env(.091)*sine(p*1.414))*env(.035)+.12*sine(5.02*p)*env(.21)
    z+=.17*env(.007)*rng.normal(size=len(t))
    z=np.tanh(z*1.87)*(1-env(.001))*np.clip(4-2*t,0,1)
    return np.stack([z+.21*np.roll(z,915)+.095*np.roll(z,1945),z+.24*np.roll(z,1318)+.085*np.roll(z,2582)],axis=1)
with wave.open('chrome.wav','wb') as w:
    w.setparams((2,2,r,0,'NONE','NONE'))
    w.writeframes((np.concatenate([make(i) for i in range(6)])*21800).astype('<i2').tobytes())
