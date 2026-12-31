import random, statistics as st
W=52; E=0.6; CHOKE=5.0
EVENTS=[(0.5,6,0.008),(1.5,4,0.008)]
def profile(start,length):
    p=[0.0]*W; mid=(length-1)/2
    for i in range(length): p[(start+i)%W]=1+mid-abs(i-mid)
    s=sum(p); return [x/s for x in p]
def years(prof,n,rng):
    out=[]; active=[]
    for y in range(n):
        tot=0.0
        for w in range(W):
            for m,d,c in EVENTS:
                if rng.random()<c: active.append([m,d])
            k=1.0
            for a in active: k*=a[0]; a[1]-=1
            active=[a for a in active if a[1]>0]
            tot+=prof[w]*k
        out.append(tot)
    return out
price=lambda q: CHOKE if q<=1e-9 else min(q**(-1/E),CHOKE)
def pct(v,q): s=sorted(v); return s[min(len(s)-1,int(q*len(s)))]
def run(h,cap,lo,hi,loss=0.026,keep=0.03):
    G=0.0; ps=[]; rev=[]; cash=0.0; gs=[]; full=0; empty_need=0
    for s in h:
        p=price(s); q=s
        if p<lo and cap>0:
            buy=min(s-lo**(-E),cap-G); q=s-buy; p=price(q); G+=buy; cash-=buy*p
            full+= G>=cap-1e-9
        elif p>hi and cap>0:
            sell=min(G,hi**(-E)-s); q=s+sell; p=price(q); G-=sell; cash+=sell*p
            empty_need+= G<=1e-9 and p>hi+1e-9
        cash-=keep*G; G*=1-loss
        ps.append(p); rev.append(s*p); gs.append(G)
    n=len(h)
    return dict(mean=sum(ps)/n,p5=pct(ps,.05),p95=pct(ps,.95),p99=pct(ps,.99),mx=max(ps),a15=sum(v>1.5 for v in ps)/n,a2=sum(v>2 for v in ps)/n,
                rev=sum(rev)/n,sd=st.pstdev(rev),cash=cash/n,stock=sum(gs)/n,full=full/n,ran_out=empty_need/n)
rng=random.Random(7)
base=years(profile(26,6),20000,rng)
for label,mult in (("balanced",1.0),("structural surplus +8%",1.08),("structural surplus +15%",1.15)):
    h=[v*mult for v in base]
    print("==",label)
    for cap,lo,hi in ((0,0,0),(0.1,0.9,1.2),(0.25,0.9,1.2),(0.5,0.9,1.2),(0.5,0.8,1.5),(1.0,0.9,1.2)):
        r=run(h,cap,lo,hi)
        print(f" granary {cap:.2f} yr band {lo}-{hi}: price mean {r['mean']:.3f} p5 {r['p5']:.3f} p95 {r['p95']:.3f} p99 {r['p99']:.3f} max {r['mx']:.2f} | >1.5: {r['a15']:.2%} >2: {r['a2']:.2%} | farm revenue {r['rev']:.3f} sd {r['sd']:.3f} | lord cash/yr {r['cash']:+.4f} | stock mean {r['stock']:.3f} full {r['full']:.1%} ran out in need {r['ran_out']:.2%}")
