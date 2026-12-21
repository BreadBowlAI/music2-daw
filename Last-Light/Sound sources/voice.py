# A small singing instrument. One syllable = beat, MIDI note, duration, onset, vowel and end, weight.
import numpy as np, wave
r=24000
beat=60/132
rng=np.random.default_rng(1023)
def save(name,x,sr=r,peak=.85):
    if peak:x=x*peak/np.max(abs(x))
    with wave.open(name+'.wav','wb') as out:
        out.setparams((1 if x.ndim==1 else x.shape[1],2,sr,0,'NONE','NONE'))
        out.writeframes(np.round(np.clip(x,-1,1)*32766).astype('<i2').tobytes())
def noise(n,l,h):
    f=np.fft.rfftfreq(n,1/r)
    x=np.fft.irfft(np.fft.rfft(rng.normal(size=n))*np.exp(-.5*((f-(l+h)/2)/((h-l)/2))**2),n)
    return x/np.std(x)
# formants in Hz and resonance amplitudes
vowels={
'i':(320,2750,3330, .34,.28),'I':(450,2310,3150,.37,.17),
'e':(520,2370,3110,.41,.22),'E':(640,2050,2990,.47,.2),
'a':(910,1510,2950,.56,.14),'A':(805,1260,2820,.53,.16),
'@':(590,1590,2730,.45,.16),'u':(350,820,2490,.45,.13),
'U':(485,1190,2560,.44,.13),'o':(580,930,2680,.65,.11),
'O':(700,1040,2690,.65,.11),'x':(870,1910,2960,.48,.17),
'l':(390,1160,2870,.24,.13),'n':(300,1840,2780,.17,.1),
'm':(270,1110,2460,.14,.09),'w':(308,700,2180,.38,.08),
'r':(430,1380,1700,.3,.32),'y':(295,2990,3580,.26,.15),
'v':(280,1190,2330,.14,.07),'d':(285,1760,2810,.18,.1),'b':(258,860,2300,.14,.09)}
unvoiced={'s':(6200,10300,.26,.094),'z':(5100,9600,.2,.071),'f':(2900,9100,.24,.091),'h':(750,4400,.155,.097),'v':(2000,6800,.096,.062),'T':(2300,9100,.174,.08),'t':(3900,9500,.35,.061),'k':(1600,5800,.46,.071),'p':(700,4500,.22,.048),'b':(400,2900,.255,.045),'d':(2600,7300,.22,.038),'g':(1200,4700,.18,.025),'S':(3000,6500,.32,.114),'j':(2500,6400,.25,.072)}
def add(x,start,y):
    i=round(start*r)
    if i<0:y=y[-i:];i=0
    n=min(len(x)-i,len(y))
    if n>0:x[i:i+n]+=y[:n]
def sing(seq,beats,shift=0,color=1.,air=.06,detail=1.,drift=0.,level=1):
    x=np.zeros(round(r*beat*beats))
    last=None
    for i,event in enumerate(seq):
        b,p,d,sy,*mod=event
        w=mod[0] if mod else 1.
        start=b*beat+rng.normal(0,.006)+drift
        a,v,c=sy.split('.')
        dur=d*beat
        pre= .093 if a and a[-1] in 'lmnwryv' else .012
        end= .092 if c and c[0] in 'mnrlv' else .01
        dur=max(.068,dur-.006)
        n=round((dur+pre)*r)
        t=np.arange(n)/r-pre
        def fric(ch,at,length,vol=1):
            lo,hi,amp,_=unvoiced[ch]
            nn=round(length*r)
            u=np.arange(nn)/nn
            env=(np.minimum(u*23,1)*(1-u)**1.96 if ch in 'pkgtbd' else np.sin(np.pi*u)**.7)
            add(x,start+at,noise(nn,lo,hi)*env*amp*w*vol*detail*(1.64 if ch in "fpkbdg" else (.81 if ch in "ts" else 1.02)))
        pos=-pre+.009
        for ch in a[::-1]:
            if ch in unvoiced:
                ll=unvoiced[ch][-1]
                pos-=ll*(.55 if ch in 'gbd' else .85)
                fric(ch,pos,ll)
                if ch in 'tkp':pos-=.032
        pos=dur-(end if c.startswith('v') else .014)
        for ch in c:
            if ch in unvoiced:
                ll=unvoiced[ch][-1]*.86
                if ch in 'tkp':pos+=.014
                fric(ch,pos,ll,.91)
                pos+=ll
        if a.startswith('b'):
            add(x,start-pre-.044,.24*np.sin(2*np.pi*166*np.arange(1250)/r)*np.sin(np.linspace(0,np.pi,1250)))
        if c and c[0] in 'mn':
            nn=int(.12*r)
            add(x,start+dur-.086,.19*np.sin(2*np.pi*440*2**((p+shift-69)/12)*np.arange(nn)/r)*np.sin(np.linspace(0,np.pi,nn)))
        on=a[-1] if a and a[-1] in vowels else v[0]
        off=c[0] if c and c[0] in vowels else v[-1]
        times=[-pre, -.016 if pre>.05 else 0,min(.052,dur*.23),dur*.49,dur*.89,dur]
        if off!=v[-1]:
            times[-2:]=[dur-min(.116,dur*.32),dur-.03]
        fs=[vowels[k] for k in (on,on,v[0],v[0],v[-1],off)]
        p0=p+shift+rng.normal(0,.035)
        first=last-p if last!=None and b-prev<.18 else rng.uniform(-1.6,-.18)
        fall=mod[1] if len(mod)>1 else (rng.uniform(-1.35,-.24) if dur>.22 else -.05)
        pitch=p0+np.clip(first,-4,4)*(1-np.clip((t+pre)/(pre+.073),0,1))**1.4+fall*np.clip((t-dur+.128)/.128,0,1)**2
        pitch+=np.sin(2*np.pi*(rng.uniform(4.7,5.9)*t+rng.random()))*(.05+.218*np.clip((t-.1)/.31,0,1))+.042*np.sin(2*np.pi*2.2*t)
        pitch+=np.interp(t,np.linspace(-pre,dur,20),rng.normal(0,.065,20))
        last=p;prev=b+d
        f0=440*2**((pitch-69)/12)
        ph=(np.cumsum(f0)/r+rng.random())*2*np.pi
        step=36
        ui=t[::step]
        f1,f2,f3,g2,g3=np.array([np.interp(ui,times,q) for q in zip(*fs)])
        ks=np.arange(1,42)[:,None]
        hz=f0[::step][None,:]*ks
        spec=0;phase=0
        for fc,bw,gg in [(f1,103,1.),(f2,153,g2),(f3,209,g3),(3830,270,.105),(4950,330,.057),(6300,620,.03)]:
            phase=phase-np.arctan((hz-fc*color)/bw)
            spec+=gg/(1+((hz-fc*color)/(bw*1.02))**2)
        spec+=.27/ks**1.6
        spec*=1/(1+(hz/2470)**1.75)
        spec[hz>10600]=0
        spec/=np.maximum(.22,np.linalg.norm(spec,axis=0))
        y=sum(np.sin(ph*k+np.interp(t,ui,phase[k-1]))*np.interp(t,ui,z) for k,z in enumerate(spec,1))
        breath=0
        for fc,bw,g in [(f1,220,.7),(f2,300,g2*1.25),(f3,455,g3*2.4),(3800+ui,520,.38)]:
            sweep=np.cumsum(np.interp(t,ui,fc))*2*np.pi*color/r
            breath+=np.interp(t,ui,np.broadcast_to(g,len(ui)))*(noise(n,-bw,bw)*np.cos(sweep)+noise(n,-bw,bw)*np.sin(sweep))
        tail=np.clip((t-dur+.18)/.18,0,1)
        y=y*(1-.44*tail)*(1-.34*air)+(.29+.83*tail+.82*np.exp(-t**2/.0014))*air*1.4*breath
        y+=air*.46*(.54*noise(n,3300,9100)+.75*noise(n,700,3700))*(.8+.55*np.sin(ph))*(1+.45*np.exp(-t**2/.004))
        env=np.interp(t,[-pre,-pre*.5,0,min(.052,dur*.32),.52*dur,max(dur-end-.014,dur*.59),dur],[0,.69 if pre>.05 else .48,.76,1.,.89,.81,0])
        env=env*(1-.34*np.clip((t-.12)/.38,0,1))*(1+.08*np.cos(t*17.4))
        y*=env*w*(.95+.05*np.sin(26*t+1))*.54
        add(x,start-pre,y)
    return np.tanh(x*1.05)*level
hook=[(.26,64,.69,'l.i.v'),(.986,61,.38,'d.@.',.74),(1.5,69,.91,'l.aI.t',1.05,-.74),(2.54,66,1.22,'.A.n',.92)]
