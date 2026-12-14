import random
W=52; E=0.6; CHOKE=5.0
def profile(start,length):
    p=[0.0]*W; mid=(length-1)/2
    for i in range(length): p[(start+i)%W]=1+mid-abs(i-mid)
    s=sum(p); return [x/s for x in p]
def years(prof,n,rng,events):
    out=[]; active=[]
    for y in range(n):
        tot=0.0
        for w in range(W):
            for m,d,c in events:
                if rng.random()<c: active.append([m,d])
            k=1.0
            for a in active: k*=a[0]; a[1]-=1
            active=[a for a in active if a[1]>0]
            tot+=prof[w]*k
        out.append(tot)
    return out
rng=random.Random(11); P=profile(26,6); N=40000
dry=years(P,N,rng,[(0.5,6,0.008),(1.5,4,0.008)])      # as shipped
wet=years(P,N,rng,[(0.75,6,0.008),(1.5,4,0.008)])     # waterworks: drought loss halved
price=lambda q: CHOKE if q<=1e-9 else min(q**(-1/E),CHOKE)
def pct(v,q): s=sorted(v); return s[min(len(s)-1,int(q*len(s)))]
OUT,SEED,TOOL,BASE=120,15,120,10   # grain_farm_e1, a week; base price 10
D0=5.0  # demand at the anchor = baseline mean supply (five regions, quality 0.6..1.4, all with tools)
def sim(regions,years_n=40000,seed=3):
    # regions: (quality, yield buff, waterworks?)
    r=random.Random(seed); ps=[]; prof=[0.0]*len(regions); sup=0.0; spend=0.0
    for _ in range(years_n):
        ms=[(wet if w else dry)[r.randrange(N)] for _,_,w in regions]
        S=sum(q*b*m for (q,b,_),m in zip(regions,ms)); p=price(S/D0)
        ps.append(p); sup+=S; spend+=p*S
        for i,((q,b,_),m) in enumerate(zip(regions,ms)):
            prof[i]+=p*BASE*(OUT*q*b*m-SEED)-TOOL
    n=years_n
    return dict(mean=sum(ps)/n,p95=pct(ps,.95),p99=pct(ps,.99),mx=max(ps),a15=sum(v>1.5 for v in ps)/n,a2=sum(v>2 for v in ps)/n,
                prof=[x/n for x in prof],sup=sup/n/D0,spend=spend/n/D0)
Q=[0.6,0.8,1.0,1.2,1.4]
base=[(q,1.0,False) for q in Q]
sc={
 "baseline":base,
 "one region alone (whole market)":[(1.0,1.0,False)],
 "grade up, worst region 0.6->0.8":[(0.8,1,False)]+base[1:],
 "grade up, middle region 1.0->1.2":base[:2]+[(1.2,1,False)]+base[3:],
 "grade up, every region +0.2":[(q+0.2,1,False) for q in Q],
 "new land: a sixth region of 0.6":base+[(0.6,1,False)],
 "waterworks, worst region":[(0.6,1.15,True)]+base[1:],
 "waterworks, middle region":base[:2]+[(1.0,1.15,True)]+base[3:],
 "waterworks, best region":base[:4]+[(1.4,1.15,True)],
 "waterworks, every region":[(q,1.15,True) for q in Q],
 "waterworks without yield buff, every region":[(q,1.0,True) for q in Q],
}
b=None
for name,reg in sc.items():
    if name.startswith("one region"):
        global_D=D0; D0=1.0; r=sim(reg); D0=global_D
    else: r=sim(reg)
    if name=="baseline": b=r
    line=f"{name}: supply {r['sup']:.3f} price mean {r['mean']:.3f} p95 {r['p95']:.3f} p99 {r['p99']:.3f} max {r['mx']:.2f} >1.5: {r['a15']:.2%} >2: {r['a2']:.2%} spend {r['spend']:.3f}"
    print(line); print("   profit/farm-week:"," ".join(f"{x:.0f}" for x in r['prof']), ("| vs baseline: "+" ".join(f"{x-y:+.0f}" for x,y in zip(r['prof'],b['prof']))) if b and len(r['prof'])>=5 and not name.startswith("one") else "")
