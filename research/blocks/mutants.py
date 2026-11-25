"""Breaks model.py one rule at a time. The checks in sim.py must notice, or the answers must change."""
import sys, types
import sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
("if c.up is not top: top=None; break","pass","two lines may meet"),
("if s.line(m) is None: return None ","if False: return None ","an event may stand on two lines"),
("if at!=G and not (m>>at)&1: return None ","pass ","a seat acts without its block in reach"),
("any(s.E[h].under!=g for g,h in e.body['honor'].items())","False","honor for a chain it wasn't given for"),
("if b['prev']!=ch.at or","if","charter blocks build on anything"),
("not e.covered or s.dropped(n,s.reach[n],ch) or any","s.dropped(n,s.reach[n],ch) or any","anyone makes charter blocks"),
("not e.covered or s.dropped(n,s.reach[n],ch) or any","not e.covered or any","dropped keys make charter blocks"),
("not e.covered or s.dropped(n,s.reach[n],ch) or any","s.level(n,s.reach[n],ch)!=2 or any","branched keys can't make charter blocks"),
(" or any(s.grants[g]['at'] is not None for g in s.grants[e.under]['path'][1:]): return None\n        change",": return None\n        change","expiring shares order the charter"),
("or not s.open(p,r): return None","or False: return None","closed decisions change the charter"),
("or s.E[p].body['change']!=change or","or","another proposal's change"),
("s.E[p].body['commons']!='charter' or ","","another commons' proposal"),
("elif p is not None: return None\n        new","elif False: return None\n        new","checkpoints naming proposals"),
("if new is None or root_of(new)!=b['root']: return None\n        c=Charter","if new is None: return None\n        c=Charter","charter roots unchecked"),
("if change and not adoptable(new,ch.state): return None","pass","lockouts adopted"),
("if change and not adoptable","if not adoptable","checkpoints need an adoptable charter"),
("return count('order')>=1 and","return","nobody left to order"),
("and count('propose')>=1 and","and","nobody left to propose"),
("count('rule')>=new['rule/charter'][1]","True","a rule nobody can meet"),
("if any(n.startswith('commons/') and n not in new for n in old): return False","pass","commons removed"),
("to[1] not in gone or","False or","ended names another seat"),
("to[1][2]!=name[6:]","False","ended under another name"),
("and s.E[p[1]].under==p[0] for p in v[2])","for p in v[2])","ended honors another chain"),
("elif not s.may_pin(b['pins'][X],ch.pins[X],X,r,ch): return None","","pins anywhere"),
("        if b not in backed: return False\n        while b in up","        while b in up","pins on what nobody stands behind"),
("if set(b['pins'])!=set(c.pins): return None","","pins of nothing"),
("if g in c.ends: out","if False: out","seats never end"),
("out.append((c.reach,1<<c.at,True))","out.append((-1,1<<c.at,True))","plain endings honor everything"),
("out.append((c.reach,1<<c.at,True))","out.append((0,1<<c.at,True))","plain endings honor nothing"),
("out+=[(s.named(h)|1<<c.at,1<<c.at,True) for x,h in c.named if x==g]","pass","ended/ ignored"),
("e.body['of']==g and e.covered","e.body['of']==g","anyone revokes"),
("not s.firmly(j,R,ch)))","True))","every revocation is firm"),
("not s.firmly(j,R,ch)))","False))","no revocation is firm"),
("by=[j for j in V(R) if not s.firmly(j,R,ch)]","by=V(R)","former clocks end sessions"),
("by=sorted(set(by)|{j for j in V(c.reach) if not s.firmly(j,c.reach,c.up)}); pinned=True; break","pinned=True; break","pinned ticks can be taken back"),
("if by:\n","if False:\n","at-block never ends"),
("out.append((hon if some else 0,","out.append((-1,","at-block honors everything"),
("out.append((hon if some else 0,","out.append((0,","at-block honors nothing"),
("hon&=s.reach[j]; some=True","hon=s.reach[j]|(hon if some else 0); some=True","at-block honors what any report reached"),
("s.E[j].body['height']>=h]","s.E[j].body['height']==h]","only that very block ends it"),
("while m and not isinstance(q,tuple) and","while False and","honor leaves out the shares"),
("if not (hon>>i)&1]","]","cuts honor nothing"),
("for g in s.grants[s.E[i].under]['path'] for hon","for g in s.grants[s.E[i].under]['path'][-1:] for hon","only the last grant's cuts"),
("if e.under==u and not s.firmly(j,R,ch):","if e.under==u:","dropped events branch chains"),
("if e.under==u and not s.firmly(j,R,ch):","if e.under==u and not s.dropped(j,R,ch):","a former key settles its fork"),
("return f is None or e.seq<f","return True","equivocation ignored"),
("return f is None or e.seq<f","return f is None","equivocation reaches back"),
("or not isinstance(e.under,tuple) and not s.full(e.under,R,ch,weak)","","shares no more than full"),
("if s.firmly(i,R,ch) if weak else s.dropped(i,R,ch): return False","","cuts ignored"),
("if s.firmly(i,R,ch) if weak else s.dropped(i,R,ch): return False","if s.firmly(i,R,ch): return False","dropped revocations do nothing"),
("if any((c.reach>>i)&1 and s.level(i,c.reach,c)>0 for c in s.path(ch)[1:] if c.reach!=R): return 1","pass","what the charter reached can be erased"),
("            if not f: continue\n","","revocations that aren't firm erase"),
("if s.reach[i]&by: return 0","pass","closes after seeing its own end"),
("if not any((s.reach[w]>>i)&1 and s.cites(w,i,g,by,R,ch) for w in bits(R) if w>i): return 0","pass","closes uncited"),
("if s.reach[w]&by&~(1<<w): return False","pass","cites after seeing the cut"),
("if w in s.blocks and (by>>w)&1: return True","pass","the ending doesn't cite"),
("return g not in s.grants[s.E[w].under]['path'] and s.could","return s.could","cites itself"),
("and s.could(w,i) and not s.firmly(w,R,ch)","and not s.firmly(w,R,ch)","powerless keys cite"),
("and s.could(w,i) and not s.firmly(w,R,ch)","and s.could(w,i)","dropped keys cite"),
("        if not s.within(w): return False\n","","spent keys cite"),
("if s.full(j,R,ch,weak):","if True:","blocks stand behind themselves"),
("while b in up and b not in out: out.add(b); b=up[b]","out.add(b)","building on a block doesn't back it"),
("if sum(up[b]==c[-1] for b in once)>1: halted=True\n            if halted or not nxt: break","if not nxt: break","rivals picked by chance"),
("if sum(up[b]==c[-1] for b in once)>1","if len(nxt)>1","a former key ends a halt"),
("c=s.back(ch.pins[X]); evs","c=[G]; evs","pins ignored"),
("or s.level(n,s.reach[n],ch)!=2 or any(s.grants[p]","or any(s.grants[p]","anyone reports"),
("s.level(n,s.reach[n],ch)!=2 or any(s.grants[p]['at'] is not None for p in s.grants[e.under]['path'][1:])","s.level(n,s.reach[n],ch)!=2","shares that end report"),
("if h==len(c):\n            if halted: return None\n","if h==len(c): pass\n","halted commons move"),
("if new is None or root_of(new)!=b['root']: return None\n        p=","if new is None: return None\n        p=","roots unchecked"),
("and s.E[p].body['change']==b['change'] and s.open","and s.open","matched by another change"),
("elif c[h]!=bid: return None","elif False: return None","late rivals are valid"),
("elif c[h]!=bid: return None","else: return None","no second reports"),
("and s.status(R,X,b,ch)=='matched' and","and","uncertified blocks carry proposals out"),
("and s.open(p,r,ch,h)","","matched while closed"),
("and s.open(p,r,ch,h)","and s.open(p,r,ch)","a block carries out its own proposal"),
("if X in c.pins and len(s.back(c.pins[X]))>h: R,ch=c.reach&~(1<<c.at),c.up; break","pass","pinned status changes"),
("        return [j for j in evs if not any(o!=j and (s.reach[j]>>o)&1 for o in evs)]","        return evs","late reports count as first"),
("and s.full(j,R,ch,True)]","and s.full(j,R,ch)]","a former key takes back its report's status"),
("if evs and all(s.valid[j][1] for j in evs): return 'matched'","if any(s.valid[j][1] for j in evs): return 'matched'","one matched report is enough"),
("or s.level(p,R,ch)!=2 or","or","dead proposals open"),
("or s.done(p,X,R,ch,below): return False",": return False","carried out twice"),
("s.E[c.at].body['change']==q and not (s.reach[p]>>c.at)&1","s.E[c.at].body['change']==q","a change can never be made again"),
("=='veto' and l>=1","=='veto' and l==2","closing vetoes don't count"),
("and l==2 and ch.live.get(seat[2])==seat: yes","and l==2: yes","former seats' approvals count"),
("and l==2 and ch.live.get(seat[2])==seat: yes","and l>=1 and ch.live.get(seat[2])==seat: yes","closing approvals count"),
("yes.add(seat)","yes.add(e.under)","every share is a voice"),
]
def answers(mod,seeds):
    import dump
    out=[]
    for i in seeds:
        m,w=dump.world(i,mod.Model); out.append(repr((w,dump.answers(m,w))))
    return out
if __name__=='__main__':
    n=int(sys.argv[1]) if len(sys.argv)>1 else 300; alive=[]; weak=[]
    base={}
    import model,dump
    from model import Ev
    W=[dump.world(i) for i in range(400)]
    def replay(mod,w):
        fz=lambda x: tuple(fz(y) for y in x) if isinstance(x,(list,tuple)) else x
        evs=[mod.Ev(e['kind'],e['under'],e['seq'],e['prev'],e['seen'],{k:(dict(v) if k in('pins','honor') else v) for k,v in e['body'].items()}) for e in w['events']]
        m=mod.Model(w['genesis'],evs); return dump.answers(m,w)
    right=[dump.answers(m,w) for m,w in W]
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try: f=sim.check(mod.Model,n,5)
        except Exception as x: f={type(x).__name__:str(x)[:60]}
        if not f:
            d=0
            for (m,w),ans in zip(W,right):
                try: d+=replay(mod,w)!=ans
                except Exception: d+=1
            if d: weak.append((name,d))
            else: alive.append(name)
    print(len(M),'mutants:',len(M)-len(alive)-len(weak),'break a promise;',len(weak),'only change answers',weak); print('unnoticed:',alive)
