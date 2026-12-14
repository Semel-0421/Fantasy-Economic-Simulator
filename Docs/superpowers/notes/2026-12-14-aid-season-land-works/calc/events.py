import random, bisect
W=52; CHOKE=5.0
EVENTS=[(0.5,6,0.008),(1.5,4,0.008)]   # data/free/events.csv: drought, bumper_harvest
def profile(start,length):
    if length>=W: return [1/W]*W
    p=[0.0]*W; mid=(length-1)/2
    for i in range(length): p[(start+i)%W]=1+mid-abs(i-mid)
    s=sum(p); return [x/s for x in p]
def years(prof,n,rng):
    out=[]; active=[]  # (mult, weeks left)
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
def pct(v,q): s=sorted(v); return s[min(len(s)-1,int(q*len(s)))]
def price(q,e): return CHOKE if q<=1e-9 else min(q**(-1/e),CHOKE)
def storage(h,e,carry,loss):
    # Yearly competitive storage: price function f(A) of what is on hand A (carry-in + harvest).
    grid=[0.02*i for i in range(1,251)]  # A from 0.02 to 5 years of demand
    f=[price(a,e) for a in grid]
    sample=sorted(h)[::max(1,len(h)//400)]
    def fv(a):
        if a<=grid[0]: return price(a,e) if a<grid[0] else f[0]
        if a>=grid[-1]: return f[-1]
        i=bisect.bisect_left(grid,a); t=(a-grid[i-1])/(grid[i]-grid[i-1]); return f[i-1]+t*(f[i]-f[i-1])
    def carry_out(a):
        ev=lambda x: sum(fv(x*(1-loss)+s) for s in sample)/len(sample)*(1-loss)/(1+carry)
        if price(a,e)>=ev(0.0): return 0.0
        lo,hi=0.0,a
        for _ in range(40):
            m=(lo+hi)/2
            if price(a-m,e)<ev(m): lo=m
            else: hi=m
        return lo
    for it in range(60):
        nf=[price(a-carry_out(a),e) for a in grid]
        d=max(abs(x-y) for x,y in zip(f,nf)); f=nf
        if d<1e-4: break
    x=0.0; ps=[]; xs=[]
    for s in h:
        a=x*(1-loss)+s; x=carry_out(a); ps.append(price(a-x,e)); xs.append(x)
    return ps,xs
rng=random.Random(7)
ca=1.0025**52-1
crops=[("grain",0.6,26,6,1-(1-0.0005)**52),("produce",0.6,22,16,1-(1-0.002)**52),("specialty",1.5,40,3,1-(1-0.0002)**52)]
flat=years(profile(0,W),20000,rng)
print(f"flat (no season): mean {sum(flat)/len(flat):.3f} p1 {pct(flat,.01):.3f} p5 {pct(flat,.05):.3f} p95 {pct(flat,.95):.3f} p99 {pct(flat,.99):.3f} min {min(flat):.3f} max {max(flat):.3f}")
for name,e,start,length,loss in crops:
    h=years(profile(start,length),20000,rng)
    n=len(h)
    print(f"== {name}: harvest mean {sum(h)/n:.3f} | untouched {sum(abs(v-1)<1e-9 for v in h)/n:.1%} | below 0.9: {sum(v<0.9 for v in h)/n:.1%} below 0.75: {sum(v<0.75 for v in h)/n:.1%} below 0.6: {sum(v<0.6 for v in h)/n:.1%} | above 1.1: {sum(v>1.1 for v in h)/n:.1%} above 1.25: {sum(v>1.25 for v in h)/n:.1%} | min {min(h):.3f} max {max(h):.3f}")
    for m in (0.5,0.75,0.9,1.15,1.25,1.5):
        p=price(m,e); print(f"   one year at x{m}: price {p:.3f} farm revenue {m*p:.3f}")
    p0=[price(v,e) for v in h]
    ps,xs=storage(h,e,ca,loss)
    for label,p in (("no carry-over",p0),("merchants carry over",ps)):
        print(f"   {label}: price mean {sum(p)/n:.3f} p5 {pct(p,.05):.3f} p50 {pct(p,.5):.3f} p95 {pct(p,.95):.3f} p99 {pct(p,.99):.3f} max {max(p):.3f} | years above 1.5: {sum(v>1.5 for v in p)/n:.2%} above 2: {sum(v>2 for v in p)/n:.2%}")
    print(f"   carry-over stock: mean {sum(xs)/n:.3f} years of demand, p95 {pct(xs,.95):.3f}, empty {sum(v<1e-6 for v in xs)/n:.1%}")
