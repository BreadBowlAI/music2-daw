from voice import *
# F# minor. 'A' = open o. x = cat. E = bed. @ = schwa.
def move(q,start,up=0):
    return [(t+start,p+up,d,v,*a) for t,p,d,v,*a in q]
def notes(s):
    return [tuple([float(t),int(p),float(d),v]+[float(z) for z in a]) for t,p,d,v,*a in (x.split() for x in s.strip().split('/'))]
verse=notes("""
.59 61 .83 bl.u. /1.57 59 1.45 s.i.ts .9 -1.8 /4.16 57 .78 w.aI.t /5.21 56 1.24 n.OI.z 1 -1.3 /
6.98 57 .44 .aI. .72 /7.61 61 .72 s.eI.vd /8.53 59 .31 d.@. .53 /9.06 57 .71 l.x.st /10.02 59 .71 t.E.n 1.14 /11.01 61 .54 s.E. .97 /11.66 59 .52 k.@.nz .81 /12.49 57 .32 .@.v .54 /12.93 56 .46 y.O.r .8 /13.46 57 1.85 v.OI.s 1 -1.6 /
16.21 61 .9 f.aI.v /17.56 64 1.37 fl.O.rz .84 /20.26 59 .68 .@.p /21.5 61 1.51 h.aI. .95 -2 /
23.53 57 .36 .aI. .72 /24 59 .68 k.aU.nt /24.84 61 .35 d.@. .63 /25.45 64 .87 w.I.n /26.44 61 .74 d.oU.z /27.46 59 .41 .x.z .71 /28 57 .33 d.eI. .76 /28.48 56 .71 g.oU. /29.46 57 1.5 b.aI. .9 -1""")
lift=notes(""".27 59 .67 w.@.n /1.47 61 .66 t.u. /2.48 64 .96 Tr.i. /4.25 64 1.39 f.O.r /7.67 61 .32 .aI. .7 /8.1 66 .89 d.oU.nt /9.45 64 .75 n.i.d /10.53 61 .4 d.@. .6 /11 64 .74 k.i.""")
# one two three four / I don't need the key anymore
lift=lift+notes("12.01 61 .44 .E.n .8 /12.5 59 .4 n.i. .72 /13 61 1.53 m.O.r .97 -2")
see=notes(""".03 61 .37 .aI. .77 /.48 64 .4 k.@.n .72 /1 66 .75 s.i. /1.9 64 .42 y.O.r .7 /2.47 61 .73 w.I.n /3.26 59 .59 d.oU. /4.06 57 .36 fr.@.m .77 /4.5 59 .29 d.@. .7 /4.99 61 .64 l.x.st /5.82 64 .59 tr.eI.n /6.54 61 1.32 h.oU.m .98 -1.1""")
dont=notes(""".23 64 .58 y.u. /1 61 .49 d.oU.nt /1.74 68 .56 h.x.v /2.38 66 .39 t.u. .74 /2.92 64 .31 l.E.t .82 /3.32 61 .31 m.i. .75 /3.74 59 1.24 .I.n /5.45 57 .32 .aI. .74 /5.95 59 .46 j.@.st .9 /6.54 61 .45 w.A.n /7.01 59 .33 n.@. .65 /7.49 64 1.79 n.oU. 1 -1.7 /9.44 61 .72 y.O.r .86 /10.48 61 1.43 h.oU.m 1 -1.26""")
h2=[(t,[64,61,68,64][i],d,v,*a) for i,(t,p,d,v,*a) in enumerate(hook)]
chorus=hook+move(h2,4)+move(see,8)+move(hook,16)+move(dont,20)
verse2=notes(""".26 61 .89 s.eI.m /1.48 59 1.2 s.i.t /4.26 57 .9 s.eI.m /5.58 56 1.44 sk.aI. 1 -2 /
7.59 57 .32 y.O.r .72 /8 61 .73 w.I.n /8.84 59 .48 d.oU.z /9.57 57 1.67 bl.x.k 1 -1.3 /11.56 59 .31 d.@. .73 /12 61 .4 w.@.n /12.5 59 .45 n.E.kst /13.09 57 .63 d.O.r /13.81 56 .33 .I.z .66 /14.3 57 1.34 w.aI.t /
16.25 61 .73 .oU. /17.49 64 1.44 n.oU. 1 -1.2 /20.15 59 .52 .oU. /21.27 61 1.18 n.oU. .9 /
23.6 57 .33 .aI. .65 /24 59 .64 d.oU.nt /24.79 61 .64 n.oU. /25.54 64 .7 w.aI. /26.51 61 .43 .aI. .71 /27.02 59 .72 w.eI.t /27.88 57 .47 .I.d .62 /28.49 56 .62 f.O.r /29.34 57 1.66 y.u. .96 -2""")
bridge=notes(""".39 59 1.07 w.@.n /4.33 61 1.02 t.u. /8.35 64 1.21 Tr.i. /12.33 66 1.51 f.O.r /16.3 68 2.01 f.aI.v 1 -2 /20.5 64 .68 d.E.n /21.43 61 1.33 .I.t /23.96 66 .95 bl.I.nks /25.54 69 2.27 tw.aI.s .95 -3""")
end=notes(".24 64 .68 .I.t /1.46 61 .89 bl.I.nks /2.76 57 2.16 tw.aI.s .87 -2")
last=chorus[:-2]+notes("29.44 66 .72 y.O.r .94 /30.39 69 1.4 h.oU.m 1 -2")
# vocal reels are cut on a grid, breaths stay with the syllable
if __name__=='__main__':
    sections=[(verse,32),(lift,16),(chorus,32),(verse2,32),(bridge,32),(last,32),(end,8)]
    lead=[]; doubles=[]
    for j,(seq,beats) in enumerate(sections):
        soft=j in [0,3,4,6]
        if soft:
            seq=[(t,p,d,v,(a or [1])[0]*rng.uniform(.85,1.0),*a[1:]) for t,p,d,v,*a in seq]
        vocal=sing(seq,beats,0,1.05,.61 if soft else .236,1.15 if soft else 1.31)
        for k,(t,p,d,v,*a) in enumerate(seq):
            if k==0 or (t-seq[k-1][0]-seq[k-1][2])<1.28:continue
            ll=int(r*rng.uniform(.16,.34))
            add(vocal,t*beat-.124-ll/r,noise(ll,1100,4200)*np.sin(np.linspace(0,np.pi,ll))**1.4*rng.uniform(.016,.035))
        if j in [0,3,4,6]:
            close=sing(seq,beats,-12,.975,.36,.67,.008)
            vocal=vocal*.91+close*.116
        lead.append(vocal*(1.36 if soft else 1.0))
        if j in [1,2,5]:
            combo=[]
            for side in [-1,1]:
                harm=[]
                for t,p,d,v,*a in seq:
                    if j==5 and (t>15 or d>.73) and side==1:
                        shift={57:4,59:5,61:3,64:4,66:3,68:3,69:4}[p]
                    elif d>.57 and side==-1:shift=-12
                    else:shift=0
                    harm.append((t,p+shift,d*.983,v,*a))
                combo.append(sing(harm,beats,.075*side,1.055+side*.095,.28,.48,.014+side*.01))
            doubles.append(np.stack(combo,axis=1))
    save('hush',np.concatenate(lead))
    save('halo',np.concatenate(doubles))
