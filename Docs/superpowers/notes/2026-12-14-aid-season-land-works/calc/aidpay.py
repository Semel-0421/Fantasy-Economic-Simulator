import csv,sys,collections,statistics as st
D=sys.argv[1]
goods={}
for r in csv.reader(l for l in open(D+"/goods.csv",encoding="utf-8") if not l.startswith("#")):
    if r[0]=="key": continue
    goods[r[0]]=dict(cat=r[1],cls=r[4],price=float(r[6]),demand=float(r[7]))
NF={"Low":.6,"Mid":1,"High":1.8,"Best":3.5}; FD={"Low":.7,"Mid":1,"High":2.5,"Best":6}
def val(g,grade,q):
    m=FD if goods[g]["cat"] in("food","drink") else NF
    return goods[g]["price"]*m[grade]*q
rec=collections.defaultdict(lambda:{"in":[],"aid":[],"out":[]})
for r in csv.reader(l for l in open(D+"/recipes.csv",encoding="utf-8") if not l.startswith("#")):
    if r[0]=="recipe": continue
    rec[r[0]][r[1]].append((r[2],r[3],float(r[4])))
U=0.7
def cls(g):
    c=goods[g]["cls"]; return c if c else "intermediate"
rows=[]
for k,v in rec.items():
    if not v["aid"] or not v["out"]: continue
    out=sum(val(*o) for o in v["out"]); main=max(v["out"],key=lambda o:val(*o))[0]
    aid=sum(val(*a) for a in v["aid"]); self_aid=sum(val(*a) for a in v["aid"] if a[0]==main)
    inp=sum(val(*a) for a in v["in"])
    # aided: out - inp - aid ; unaided: U*out - inp  (inputs assumed used in full either way)
    gain=(1-U)*out
    # break-even output price ratio b: (1-U)*out*b = other_aid + self_aid*b
    other=aid-self_aid
    b=other/(gain-self_aid) if gain>self_aid else float("inf")
    rows.append((k,main,cls(main),out,inp,aid,gain,b))
print("recipes with aid:",len(rows))
for c in ("necessity","luxury","semi","intermediate"):
    R=[r for r in rows if r[2]==c]
    bs=sorted(r[7] for r in R); net=[(r[6]-r[5])/r[3] for r in R]; share=[r[5]/r[3] for r in R]
    print(f"== {c}: {len(R)} recipes | aid cost / aided output value: median {st.median(share):.1%} (min {min(share):.1%} max {max(share):.1%}) | net gain at base prices, share of output value: median {st.median(net):+.1%} min {min(net):+.1%} max {max(net):+.1%}")
    print(f"   break-even output price ratio: min {bs[0]:.2f} median {st.median(bs):.2f} max {bs[-1]:.2f} | pays at base price: {sum(b<1 for b in bs)}/{len(bs)} | pays at 0.55: {sum(b<0.552 for b in bs)} | pays at 0.79: {sum(b<0.788 for b in bs)}")
for k in ("grain_farm_e1","grain_farm_e4","produce_farm_e1","produce_farm_e4","saffra_garden_e1","bakery_e1","bakery_e4"):
    for r in rows:
        if r[0]==k: print(f"   {k}: out {r[3]:.0f} in {r[4]:.0f} aid {r[5]:.0f} gain {r[6]:.0f} net {r[6]-r[5]:+.0f} break-even {r[7]:.2f}")
import json; json.dump([(r[0],r[2],r[7]) for r in rows],open(sys.argv[2],"w"))
