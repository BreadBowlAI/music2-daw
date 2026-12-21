from voice import *
# Platform foley synthesized from resonant metal, air and sliding elastic tones.
t=np.arange(2*r)/r
s=np.sin
pi=np.pi
e=lambda k:np.exp(-t*k)
ph=lambda f:np.cumsum(f)*2*pi/r
ns=lambda l,h:noise(len(t),l,h)
def wide(y,amount=.2,tail=.16):
    return np.stack([y+amount*sum(np.roll(y,round(r*d))*a for d,a in zip(rng.uniform(.007,tail,12),rng.uniform(-.5,.5,12))) for i in range(2)],axis=1)
def ping(f,ratios,decay):
    return sum(s(2*pi*t*f*k+rng.random())*a*e(decay*k**.58) for k,a in ratios)
def ms(x,dt):
    return np.roll(x,round(r*dt/1000))
def pneumatic():
    metal=ping(296,[(1,.8),(1.42,.48),(2.98,.44),(4.79,.37),(9.31,.22),(13,.16)],14)
    thud=s(ph(166+380*e(70)))*e(22)
    crack=ns(1600,7800)*e(23)
    wh=ns(5600,10100)*e(8)
    slap=metal*.65+thud*1.38+crack*.77+wh*.23
    return wide(np.tanh(slap+.53*ms(slap,13)+.49*ms(slap,36)),.16,.09)
def rubber():
    a=ph(92.5*(1+6*e(37)+.22*s(2*pi*t*4)*e(4)+3*np.exp(-((t-.18)/.048)**2)))
    y=s(a+(.45+3*e(15))*s(a*2.003+2*e(18)*s(a*3.42)))+.46*s(2*a)
    return wide(np.tanh(y*2.4)*e(6),.09)
def click():
    y=s(ph(680+2600*e(77)))*e(102)+ns(4500,11000)*e(240)+ping(880,[(1,.44),(2.66,.55),(4.39,.35)],56)
    return wide(y+.46*ms(y,31),.17,.044)
def hiss():
    x=[]
    for i in range(2):
        f=ph(650+1960*t+16*s(38*t))
        steam=ns(2400,7500)*.28+ns(750,3100)*.45+ns(0,120)*s(f)*.39
        x.append(steam*e(2.6)*(1-e(70))+s(f*1.5)*e(3)*.12)
    return np.stack(x,axis=1)
def wheels():
    y=np.zeros((2*r,2))
    for i in range(2):
        y[:,i]+=ns(120,540)*.47+ns(570,2700)*.16+ns(0,55)*.18*s(2*pi*1108*t)+.08*ns(4500,9200)
    y+=np.stack([s(2*pi*t*277+s(t*7))]*2,axis=1)*.21
    for j in [0, .32,.92,1.24]:
        y+=ms(wide(ping(179,[(1,.54),(1.9,.47),(4.12,.38)],24)+ns(500,4200)*e(50)*.53),1000*j)
    return y
def shard():
    y=0
    for k in range(38):
        q=rng.uniform(.015,.9)**2
        y=y+ms(ping(rng.uniform(1180,2580),[(1,.7),(1.3,.32),(2.4,.24)],rng.uniform(12,55)),q*1000)*e(2.2)
    return wide(y,.28)
parts=[]
for f in [pneumatic,rubber,click,hiss,wheels,shard]:
    x=f()*np.clip(np.minimum(t/.00066,(2-t)/.08),0,1)[:,None]
    parts.append(.85*x/np.max(abs(x)))
save('platform',np.concatenate(parts),peak=None)
