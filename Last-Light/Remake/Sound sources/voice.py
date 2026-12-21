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
unvoiced={'s':(6200,10300,.26,.094),'z':(5100,9600,.2,.071),'f':(2900,9100,.24,.091),'h':(750,4400,.155,.097),'v':(2000,6800,.096,.062),'T':(2300,9100,.174,.08),'t':(4200,8600,.29,.056),'k':(1100,4700,.32,.054),'p':(700,4500,.22,.048),'b':(400,1900,.28,.038),'d':(2600,7300,.22,.038),'g':(1200,4700,.18,.025),'S':(3000,6500,.32,.114),'j':(2500,6400,.25,.072)}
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
        start=b*beat+rng.normal(0,.009)+drift
        gentle=air>.3
        a,v,c=sy.split('.')
        dur=d*beat
        pre= .093 if a and a[-1] in 'lmnwryv' else .012
        end= .092 if c and c[0] in 'mnrlv' else .01
        if i+1 < len(seq):
            nb,_,_,nsy,*_=seq[i+1]
            nxt=nsy.split('.')[0]
            reserve=.034
            if nxt and nxt[0] in 'tkpdgb':reserve=.09
            if nxt and nxt[0] in 'sSvfh':reserve=.062
            if c and c[-1] in 'stzv': reserve+=.018
            dur=min(dur,(nb-b)*beat-reserve)
        dur=max(.067,dur)
        n=round((dur+pre)*r)
        t=np.arange(n)/r-pre
        def fric(ch,at,length,vol=1):
            lo,hi,amp,_=unvoiced[ch]
            nn=round(length*r)
            u=np.arange(nn)/nn
            env=(np.minimum(u*27,1)*(1-u)**1.02 if ch in 'pkgtbd' else np.sin(np.pi*u)**.7)
            add(x,start+at,noise(nn,lo,hi)*env*amp*w*vol*detail*(1.42 if ch in "fpkbg" else (.76 if ch in "sz" else 1.21)))
        pos=-pre+.015
        if a and a[0] in 'pktbgd':
            pos+=.003
            ll=int(.055*r)
            add(x,start-.039,noise(ll,700,3700)*np.sin(np.linspace(0,np.pi,ll))*.093*detail)
        if a.startswith('h'):
            pos+=.028
            ll=int(.135*r)
            add(x,start-.099,noise(ll,950,3200)*np.sin(np.linspace(0,np.pi,ll))*.097*detail)
        for ch in a[::-1]:
            if ch in unvoiced:
                ll=unvoiced[ch][-1]
                pos-=ll*(.48 if ch in 'gbd' else .76)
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
        fall=mod[1] if len(mod)>1 else (rng.uniform(-1.3,-.14) if dur>.22 else -.05)
        pitch=p0+np.clip(first,-4,4)*(1-np.clip((t+pre)/(pre+.096),0,1))**1.4+fall*np.clip((t-dur+.11)/.11,0,1)**2
        pitch+=np.sin(2*np.pi*(rng.uniform(4.7,5.9)*t+rng.random()))*(.05+.149*np.clip((t-.1)/.31,0,1))+.042*np.sin(2*np.pi*2.2*t)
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
        spec+=.25/ks**1.55
        spec*=1/(1+(hz/(1840 if gentle else 2770))**1.7)
        spec[0]*=1.45 if gentle else 1.14
        spec*=np.exp(-.34*np.exp(-.5*((hz-880)/310)**2))
        spec[hz>10600]=0
        spec/=np.maximum(.22,np.linalg.norm(spec,axis=0))
        y=sum(np.sin(ph*k+np.interp(t,ui,phase[k-1]))*np.interp(t,ui,z) for k,z in enumerate(spec,1))
        breath=0
        for fc,bw,g in [(f1,220,.7),(f2,300,g2*1.25),(f3,455,g3*2.4),(3800+ui,520,.38)]:
            sweep=np.cumsum(np.interp(t,ui,fc))*2*np.pi*color/r
            breath+=np.interp(t,ui,np.broadcast_to(g,len(ui)))*(noise(n,-bw,bw)*np.cos(sweep)+noise(n,-bw,bw)*np.sin(sweep))
        tail=np.clip((t-dur+.18)/.18,0,1)
        openV=np.clip((t+pre)/(dur+pre),0,1)
        flow=np.sin(openV*np.pi)**.6
        y=y*(1-.65*tail)*(1-.78*air)*(.89+.11*flow)
        y+=(.28+.31*tail+.42*np.exp(-t**2/.0019))*air*1.03*breath*(.78+.25*np.sin(ph+.6))
        y+=.022*np.sin(ph*.5)*np.exp(-t**2/.005)
        y+=air*.23*(.54*noise(n,3300,9100)+.75*noise(n,700,3700))*(.8+.55*np.sin(ph))*(1+.45*np.exp(-t**2/.004))
        env=np.interp(t,[-pre,-pre*.5,0,min(.052,dur*.32),.52*dur,max(dur-end-.014,dur*.59),dur],[0,.69 if pre>.05 else .48,.76,1.,.89,.81,0])
        env=env*(1-.28*np.clip((t-.12)/.38,0,1))*(1+.08*np.cos(t*17.4))
        y*=env*w*(.95+.05*np.sin(26*t+1))*.54
        add(x,start-pre,y)
    return np.tanh(x*1.05)*level
hook=[(.231,64,.71,'l.i.v'),(.986,61,.33,'d.@.',.74),(1.5,69,.91,'l.aI.t',1.05,-.74),(2.54,66,1.31,'.A.n',.92)]
