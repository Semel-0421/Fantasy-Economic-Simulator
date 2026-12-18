import csv,statistics as st,collections,pathlib
p=pathlib.Path(__file__).resolve().parent
r=list(csv.DictReader((p/'times.csv').open(encoding="utf-8-sig")))
for d in ['free','fullscale']:
 for phase in ['normal','profile']:
  a=[x for x in r if x['dataset']==d and x['pass']==phase]
  print(d,phase,[(x['name'],round(float(x['ms']),2)) for x in a if x['kind']=='init'])
  b=[x for x in a if x['name']=='total']
  assert len(b)==52
  print('sum',sum(float(x['ms']) for x in b))
  if phase=='normal':
   for k in ['ordinary','quarter_open','quarter_close','year_open','year_close']:
    vals=[(float(x['ms']),x['turn']) for x in b if x['kind']==k]
    print(k,len(vals),round(st.mean(x[0] for x in vals),2),round(st.median(x[0] for x in vals),2),max(vals))
  else:
   c=collections.Counter()
   for x in a:
    if x['kind']!='init':c[x['name']]+=float(x['ms'])
   print([(k,round(v,1),round(v/c['total']*100,1)) for k,v in c.most_common(11)])
   for k in ['ordinary','quarter_open','year_open','year_close']:
    z=collections.Counter()
    for x in a:
     if x['kind']==k:z[x['name']]+=float(x['ms'])
    print(k,[(n,round(v/z['total']*100,1)) for n,v in z.most_common(5)])
