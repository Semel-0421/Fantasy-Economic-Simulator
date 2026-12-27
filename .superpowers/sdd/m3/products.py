"""Every product in production code: one line per statement that holds one. rustfmt writes a binary
star with a space on both sides, a dereference without."""
import re,sys,glob
OPS=re.compile(r'(?<=\s)\*(?=\s)|(?<=\s)\*=|\b(?:wrapping|saturating|checked|overflowing)_mul\b|\.product\b|\bi64::mul\b|\bpow\(')
def clean(s):
    s=re.sub(r'//[^\n]*',lambda m:'',s)
    s=re.sub(r'"(?:\\.|[^"\\])*"',lambda m:'""'+'\n'*m.group().count('\n'),s)
    # drop #[cfg(test)] items with a body
    out=s
    while True:
        m=re.search(r'#\[cfg\((?:test|any\(test[^\]]*|feature = "")\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))? )?(?:mod|fn|impl|struct|use)\b[^{;]*([{;])',out)
        if not m: return out
        if m.group(1)==';': e=m.end()
        else:
            d=1;e=m.end()
            while d: d+={'{':1,'}':-1}.get(out[e],0); e+=1
        out=out[:m.start()]+re.sub(r'[^\n]','',out[m.start():e])+out[e:]
n=0;files=0
for root in sys.argv[1:]:
  for f in sorted(glob.glob(root+'/**/*.rs',recursive=True)):
    if re.search(r'tests?\.rs$|/tests/|_tests/|/testing/|testing\.rs$|/rig\.rs$',f): continue
    files+=1
    s=clean(open(f).read())
    last=-1
    for m in OPS.finditer(s):
        a=max(s.rfind(c,0,m.start()) for c in ';{}'); 
        e=min([x for x in (s.find(c,m.end()) for c in ';{}') if x>=0] or [len(s)])
        n+=1
        line=s.count('\n',0,m.start())+1
        if a==last: continue
        last=a
        t=' '.join(s[a+1:e].split())
        print(f"{f.replace('fes-','').replace('/src','')}:{line}\t{t[:330]}")
print('OPS',n,'FILES',files,file=sys.stderr)
