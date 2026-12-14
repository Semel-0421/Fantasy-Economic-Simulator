import csv,sys,collections,statistics as st
sys.path.insert(0,sys.argv[2])
D=sys.argv[1]; U=0.7; E=0.6
goods={}
for r in csv.reader(l for l in open(D+"/goods.csv",encoding="utf-8") if not l.startswith("#")):
    if r[0]!="key": goods[r[0]]=dict(cat=r[1],cls=r[4] or "intermediate",price=float(r[6]))
NF={"Low":.6,"Mid":1,"High":1.8,"Best":3.5}; FD={"Low":.7,"Mid":1,"High":2.5,"Best":6}
def val(g,grade,q): return goods[g]["price"]*(FD if goods[g]["cat"] in("food","drink") else NF)[grade]*q
rec=collections.defaultdict(lambda:{"in":[],"aid":[],"out":[]})
for r in csv.reader(l for l in open(D+"/recipes.csv",encoding="utf-8") if not l.startswith("#")):
    if r[0]!="recipe": rec[r[0]][r[1]].append((r[2],r[3],float(r[4])))
rows=[]
for k,v in rec.items():
    if not v["aid"] or not v["out"]: continue
    out=sum(val(*o) for o in v["out"]); outs={o[0] for o in v["out"]}
    seed=sum(val(*a) for a in v["aid"] if a[0] in outs); tools=sum(val(*a) for a in v["aid"] if a[0] not in outs)
    main=max(v["out"],key=lambda o:val(*o))[0]
    rows.append((k,goods[main]["cls"],out,seed,tools,(tools+seed)/((1-U)*out-0) if False else None))
seeded=[r for r in rows if r[3]>0]
print("recipes with aid",len(rows),"| with seed (own output as aid):",len(seeded))
print(" seed share of output value: median %.1f%% min %.1f%% max %.1f%%"%tuple(100*f([r[3]/r[2] for r in seeded]) for f in (st.median,min,max)))
for c in ("necessity","luxury","semi","intermediate"):
    R=[r for r in rows if r[1]==c]
    old=[(r[4])/((1-U)*r[2]-r[3]) if (1-U)*r[2]>r[3] else 9 for r in R]
    new=[r[4]/((1-U)*r[2]) for r in R]
    net=[((1-U)*r[2]-r[4])/r[2] for r in R]
    print(f"== {c} {len(R)}: tools break-even price, seed optional -> mandatory: median {st.median(old):.2f} -> {st.median(new):.2f}, max {max(old):.2f} -> {max(new):.2f} | pays at base {sum(b<1 for b in old)} -> {sum(b<1 for b in new)} | pays at 0.55: {sum(b<.552 for b in old)} -> {sum(b<.552 for b in new)} | net gain median {st.median(net):+.1%}")
print(" still losing at base:",sorted((round(r[4]/((1-U)*r[2]),2),r[0]) for r in rows if r[4]/((1-U)*r[2])>=1))
# land quality
Q=[0.6,0.8,1.0,1.2,1.4]
def land(name,case):
    r=next(x for x in rows if x[0]==name); out,seed,tools=r[2],r[3],r[4]
    thr=tools/((1-U)*out)   # tools pay when q*p > thr
    for label,d0 in (("balanced without tools",sum(U*q for q in Q)),("balanced with tools everywhere",sum(Q))):
        adopt=set()
        for _ in range(20):
            S=sum(q*(1 if q in adopt else U) for q in Q); p=(d0/S)**(1/E)
            new={q for q in Q if q*p>thr}
            # stable set: best land first
            if new==adopt: break
            adopt={q for q in sorted(Q,reverse=True)[:max(len(adopt)+(1 if len(new)>len(adopt) else -1),0)]}
        S=sum(q*(1 if q in adopt else U) for q in Q); p=(d0/S)**(1/E)
        p0=(d0/sum(U*q for q in Q))**(1/E)
        print(f" {name} [{label}] tools pay when quality x price > {thr:.2f}; price without tools {p0:.3f}, with adopters {sorted(adopt)} price {p:.3f}")
        for q in Q:
            base=p0*(U*out*q-seed); un=p*(U*out*q-seed); ai=p*(out*q-seed)-tools
            now=ai if q in adopt else un
            print(f"    land {q}: profit nobody uses tools {base:7.0f} | now {now:7.0f} ({'tools' if q in adopt else 'none '}) | other choice {un if q in adopt else ai:7.0f}")
for n in ("grain_farm_e1","produce_farm_e1","grain_farm_e4","produce_farm_e4"): land(n,0)
