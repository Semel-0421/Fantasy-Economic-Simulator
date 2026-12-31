import sys
W=52; ADJ,MAXSTEP,ANCH,PRESS=0.25,0.15,0.02,0.25; CAP=2.0; CHOKE=5.0
def profile(start,length,annual):
    p=[0.0]*W; mid=(length-1)/2
    for i in range(length): p[(start+i)%W]=1+mid-abs(i-mid)
    s=sum(p); return [x*annual/s for x in p]
def price(q,e):
    if q<=1e-9: return CHOKE
    return min(q**(-1/e),CHOKE)
def equilibrium(h,e,carry,loss):
    # Competitive storage, perfect foresight: storing starts in week t at price P, the price
    # rises by g a week while stock is held, the stock ends in week t+n-1; other weeks clear on harvest alone.
    g=(1+carry)/(1-loss); best=None
    def path(t,n,P):
        I=0.0; x=[0.0]*W; pr=[None]*W; q=[0.0]*W
        for k in range(n):
            w=(t+k)%W; pr[w]=P*g**k; q[w]=pr[w]**(-e)
            I=I+h[w]-q[w]
            if I<-1e-12 and k<n-1: return None,I
            x[w]=max(I,0.0); I=max(I,0.0)*(1-loss) if k<n-1 else I
        return (x,pr,q),I
    for t in range(W):
        if h[t]<=0: continue
        for n in range(2,W+1):
            lo,hi=1e-3,CHOKE
            for _ in range(100):
                m=(lo+hi)/2; r,I=path(t,n,m)
                if r is None or I<0: lo=m   # price too low: stock ran out
                else: hi=m
            r,I=path(t,n,hi)
            if r is None or abs(I)>1e-6: continue
            x,pr,q=r; x[(t+n-1)%W]=0.0
            for k in range(n,W):
                w=(t+k)%W; q[w]=h[w]; pr[w]=price(h[w],e)
            ok=all(pr[(w+1)%W]*(1-loss)<=pr[w]*(1+carry)*(1+1e-6) for w in range(W))
            if ok: best=(x,q); break
        if best: break
    if not best: raise SystemExit("no equilibrium")
    return best
def engine(q,e):
    r,stock=1.0,0.0; out=None
    for year in range(30):
        ps=[];short=0
        for w in range(W):
            d=min(r**(-e),CAP) if r<CHOKE else 0.0
            eff=q[w]+PRESS*stock; t=d+eff
            p=(d-eff)/t if t else 0
            sold=min(d,stock+q[w]); short+= sold<d*0.98
            stock=stock+q[w]-sold
            r+=r*max(-MAXSTEP,min(MAXSTEP,ADJ*p))+ANCH*(1-r); ps.append(r)
        out=(min(ps),max(ps),short)
    return out
crops=[("grain",0.6,26,6,0.0005),("produce",0.6,22,16,0.002),("specialty",1.5,40,3,0.0002)]
carry=0.0025
for name,e,start,length,loss in crops:
    print("==",name,"e",e,"loss/wk",loss,"carry/wk",carry)
    res={}
    for mult in (1.0,1/0.7):
        h=profile(start,length,W*mult)
        x,q=equilibrium(h,e,carry,loss)
        p=[price(v,e) for v in q]
        hv=sum(h); farm=sum(h[w]*p[w] for w in range(W)); cons=sum(q[w]*p[w] for w in range(W))
        lost=sum(loss*v for v in x)
        flat=W*mult*price(mult,e)
        lo,hi,short=engine(q,e)
        res[mult]=farm
        print(f" supply x{mult:.3f}: price min {min(p):.3f} (week {p.index(min(p))+1}) max {max(p):.3f} (week {p.index(max(p))+1}) swing {max(p)/min(p)-1:.1%}"
              f" | farm price {farm/hv:.3f} farm revenue {farm:.2f} vs flat {flat:.2f} ({farm/flat:.1%}) | consumers pay {cons:.2f}, merchant gross {cons-farm:.2f} ({(cons-farm)/cons:.1%})"
              f" | lost {lost:.2f} ({lost/hv:.1%}) peak stock {max(x):.1f} wk | engine rule: min {lo:.3f} max {hi:.3f} short weeks {short}")
    print(f" aid (output type) farm revenue factor {res[1/0.7]/res[1.0]:.3f}")
