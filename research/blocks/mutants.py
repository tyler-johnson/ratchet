"""Breaks model.py one rule at a time. The scenarios or the checks in sim.py must notice, or the answers must change."""
import random, sys, types
import sim
from model import G, Model, bits, root_of
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
("if len(set(e.seen)-{e.prev})>MAX_SEEN: return None","pass","an event lists any number of events it has seen"),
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
("        if not all(s.valid[j][1] for j in evs): return 'unmatched'","        if not any(s.valid[j][1] for j in evs): return 'unmatched'","one matched report is enough"),
("or s.level(p,R,ch)!=2 or","or","dead proposals open"),
("or s.done(p,X,R,ch,below): return False",": return False","carried out twice"),
("s.E[c.at].body['change']==q and not (s.reach[p]>>c.at)&1","s.E[c.at].body['change']==q","a change can never be made again"),
("=='veto' and l>=1","=='veto' and l==2","closing vetoes don't count"),
("and l==2 and ch.live.get(seat[2])==seat: yes","and l==2: yes","former seats' approvals count"),
("and l==2 and ch.live.get(seat[2])==seat: yes","and l>=1 and ch.live.get(seat[2])==seat: yes","closing approvals count"),
("yes.add(seat)","yes.add(e.under)","every share is a voice"),
# draft 6: a report judged again at its block's first pin, under every rule on its proposal's span (P250, P251)
("        lo=s.left_out(evs,X,h,ch)\n        return 'unmatched' if lo is True","        lo=False\n        return 'unmatched' if lo is True","a pin judges nothing again (round 4's H2)"),
("            if v not in out: out.append(v)\n        return out","            if v not in out: out.append(v)\n        return out[-1:]","only the rule in force where judged"),
("            if v is None: return None\n","            if v is None: continue\n","a rule removed on the span is passed over"),
("        return len(yes)>=max(r[1] for r in rules)","        return len(yes)>=min(r[1] for r in rules)","the easiest rule on the span"),
("        path=s.path(ch); return path[path.index(s.line(s.reach[p])):]","        path=s.path(ch); return path[-1:]","the span is where it is judged alone"),
("if not (c.reach>>j)&1]\n            changed=","]\n            changed=","every charter block before the pin is left out"),
("            changed=[c for c in left if s.cchange(c)]","            changed=left","a left-out checkpoint judges again"),
("            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)","            Rs=(s.reach[j]&~(1<<j))|changed[0].reach; ch_=s.line(Rs)","synced with the first left-out change only"),
("            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)","            Rs=pin.reach&~(1<<pin.at); ch_=s.line(Rs)","judged again over all the pin knew"),
("        return next((c for c in s.path(ch)[1:] if X in c.pins and b in s.back(c.pins[X])),None)","        return next((c for c in s.path(ch)[1:] if X in c.pins and len(s.back(c.pins[X]))>len(s.back(b))-1),None)","the first pin of the height on any branch judges again"),
("            J_=lambda p=p,Rs=Rs,ch_=ch_,j=j: s.rjudge(p,Rs,ch_,h,j,kind)","            J_=lambda p=p,Rs=Rs,ch_=ch_,j=j: s.rjudge(p,Rs,ch_,None,j,kind)","judged again on the head, not as of the block before"),
("        if any(J is None or J!='held' and not J['open'] for _,J in js): return True","        if js and all(J is None or J!='held' and not J['open'] for _,J in js): return True","one report judged again and matched shields the others"),
# draft 9, from round 3: a pin only closes (P265); carried out once, its second clause (A694)
("        if not all(s.own_ok(j,J) for j,J in s.own_pinned(evs,X,h,ch)): return 'unmatched'      # a pin only closes (P265)\n","","the blocks below never read as final at a pin (round 3's R3)"),
# draft 10, round 4's C1: the trigger compares only the blocks below above the report's own line's last pin (P270)
("        return len(s.back(cr.pins[X])) if c is cr else 1","        return len(s.back(cr.pins[X]))+1 if c is cr else 1","the as-final trigger skips the first block above the report's own line's last pin"),
(" or any(s.E[j].body['proposal']==p for j in s.reports(b,h,R,X,ch))): return True","): return True","carried out only where the proposal hadn't seen its block reported"),
]
# Two change nothing, and stay to say so. 'closes after seeing its own end': whatever reaches an event that saw a cut
# saw it too, so nothing cites it. 'cites itself': an event under the cut grant can cite only if the cut honors it; an
# ending by block then honors all it reaches, and the revocation or charter block making any other cut cites that already.
def lie(W):
    """A well-formed event with something wrong in it, or something a careful member wouldn't write."""
    r,m=W.r,W.m; c=r.choice(m.leaves()); A=m.on(c); gs,_=W.live(c); u=r.choice(gs); ids=list(bits(A)); k=r.random()
    if not ids: return
    def get(kind,X=None):
        o=[j for j in ids if m.E[j].kind==kind and (X is None or m.E[j].body['commons']==X)]
        return r.choice(o) if o else None
    if k<.3:                                              # a proposal pushed through by everyone, then its block, with a lie
        st=c.state; q=r.choice(['drop','foreign','lock','noprop','side','seat','noorder','bad','twice'])
        ended=lambda ref: ('ended',ref,tuple((m.E[j].under,j) for j in r.sample(ids,min(3,len(ids)))))
        x=r.choice(W.names); cur=st.get('seat/'+x); other=r.choice(list(m.grants))
        ch={'drop':(('commons/main',('commons',),None),),'foreign':(('seat/'+x,cur,('seat','z',('order','propose','rule'))),('ended/'+x,st.get('ended/'+x),ended(other))),
            'lock':(('rule/charter',st.get('rule/charter'),('rule',r.randint(2,6))),),'noprop':tuple(('seat/'+y,st['seat/'+y],('seat','y',('order','rule'))) for y in W.names if 'seat/'+y in st),
            'noorder':tuple(('seat/'+y,st['seat/'+y],('seat','y',('propose','rule'))) for y in W.names if 'seat/'+y in st),
            'side':(('commons/side',st.get('commons/side'),('commons',)),),'seat':(('seat/'+x,cur,cur),),'bad':((r.choice(['rule/x','seat/q','commons/q','ended/q']),None,('odd',)),),'twice':(('seat/'+x,cur,None),('ended/'+x,st.get('ended/'+x),ended(c.live.get(x,other))))}[q]
        pr=W.put(u,'proposal',dict(commons='charter',change=ch),K=A)
        if pr is None: return
        for g in c.live.values(): W.put(g,'ruling',dict(target=pr,say='approve'),K=m.on(c))
        K=m.on(c); new=m.apply(c.state,ch)
        if new is None: new=dict(c.state)
        pins={k2[8:]:(m.chain(K,k2[8:],c)[0][-1] if k2[8:] in c.pins else G) for k2 in new if k2.startswith('commons/')}
        b=dict(commons='charter',prev=c.at,change=ch,root=root_of(new),proposal=pr,pins=pins); g=r.choice(list(c.live.values()))
        W.put(g,'block',b,K=K); return
    if k<.75:                                             # a block with one field wrong
        j=get('block')
        if j is None or r.random()<.5:
            X=r.choice(['charter','main']); pr=get('proposal',X); b=W.body(X,A,pr,m.E[pr].body['change'] if pr is not None else ()) if X!='charter' or pr is None or True else None
            if b is None: b=W.body('charter',A,None,())
        else: b=m.E[j].body
        b=dict(b); f=r.choice([x for x in b if x!='commons'])
        if f=='proposal': b[f]=r.choice([get('proposal'),None,get('ruling')])
        elif f=='root': b[f]='no'
        elif f=='change': q=get('proposal'); b[f]=m.E[q].body['change'] if q is not None else ()
        elif f=='pins':
            p=dict(b[f]); o=[m.valid[j][0] for j in m.valid]+[G,'none']; w=r.choice(['swap','drop','add'])
            if w=='swap' and p: p[r.choice(list(p))]=r.choice(o)
            elif w=='drop' and p: del p[r.choice(list(p))]
            else: p['nowhere']=G
            b[f]=p
        elif f=='height': b[f]+=r.choice([-1,1])
        elif f=='prev': b[f]=r.choice([c.at]+[x.at for x in m.path(c)]) if b['commons']=='charter' else r.choice([m.valid[j][0] for j in m.valid]+[G])
        W.put(u,'block',b,K=A if r.random()<.7 else m.reach[r.choice(ids)],fork=r.random()<.3)
        return
    if k<.9:                                              # a revocation by whoever, honoring whatever
        j=get('share')
        if j is not None: W.put(r.choice(list(m.grants)),'unshare',dict(of=j,honor={r.choice(gs):r.choice(ids) for _ in range(3)}),K=A)
        return
    t=get('proposal')
    if t is not None: W.put(u,'ruling',dict(target=t,say=r.choice(['approve','veto'])),K=A)
def world(seed,M=Model):
    """A world grown by sim.py, then lied in, and its queries: the events as admitted, in order, refused ones too."""
    r=random.Random(seed); W=sim.World(r,M); dirty=r.random()<.6; ev=[]; real=W.m.admit
    def keep(e): ev.append(e); return real(e)
    W.m.admit=keep
    for _ in range(r.randint(8,45)): W.step(dirty)
    if r.random()<.7:
        for _ in range(12): W.naughty()
    if r.random()<.7:
        for _ in range(8): lie(W)
    if r.random()<.5:                                     # things that aren't events
        for _ in range(4):
            if not ev: break
            e=r.choice(ev); x=r.choice(['gap','cross','start','cite'])
            f=type(e)(e.kind,e.under,e.seq,e.prev,e.seen,e.body)
            if x=='gap': f.seq+=r.choice([1,-1,3])
            elif x=='cross': f.prev=r.randrange(len(ev)); f.seq=ev[f.prev].seq+1
            elif x=='start': f.prev=None
            else: f.seen=tuple(set(f.seen)|{r.randrange(len(ev)) for _ in range(3)})
            W.m.admit(f)
    m=W.m; live=[i for i,e in enumerate(m.E) if e is not None]
    qs=[dict(line=c.at) for c in m.leaves()[:5]]+[dict(heads=[i]) for i in r.sample(live,min(3,len(live)))]+[dict(heads=sorted(r.sample(live,min(2,len(live))))) for _ in range(3)]
    return m,dict(genesis=m.gen,events=[(e.kind,e.under,e.seq,e.prev,e.seen,dict(e.body)) for e in ev],queries=qs)
def answers(m,w):
    """Refusals, leaves, and at each query the charter, chains, halts, levels, statuses and open decisions."""
    out=[]
    for q in w['queries']:
        if 'line' in q: c=m.root if q['line']==G else m.blocks[q['line']]; R=m.on(c)
        else:
            R=0
            for i in q['heads']: R|=m.reach[i]
            c=m.line(R)
            if c is None: out.append(None); continue
        out.append(dict(charter=[x.at for x in m.path(c)],chains={x:m.chain(R,x,c)[0] for x in c.pins},halted={x:m.chain(R,x,c)[1] for x in c.pins},levels={str(i):m.level(i,R,c) for i in bits(R)},
            status={x:{b:m.status(R,x,b,c) for b in m.chain(R,x,c)[0][1:]} for x in c.pins},open=[i for i in bits(R) if m.E[i].kind=='proposal' and m.open(i,R,c)]))
    return dict(refused=[i for i,e in enumerate(m.E) if e is None],leaves=sorted([c.at for c in m.leaves()],key=str),queries=out)
if __name__=='__main__':
    n=int(sys.argv[1]) if len(sys.argv)>1 else 300; alive=[]; weak=[]
    W=[world(i) for i in range(400)]
    def replay(mod,w):
        m=mod.Model(w['genesis'],[mod.Ev(k,u,q,p,sn,dict(b)) for k,u,q,p,sn,b in w['events']]); return answers(m,w)
    right=[answers(m,w) for m,w in W]
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try: f=[k for k,v in sim.scenarios(mod.Model) if not v] or sim.check(mod.Model,n,5)
        except Exception as x: f={type(x).__name__:str(x)[:60]}
        if not f:
            d=0
            for (m,w),ans in zip(W,right):
                try: d+=replay(mod,w)!=ans
                except Exception: d+=1
            if d: weak.append((name,d))
            else: alive.append(name)
    print(len(M),'mutants:',len(M)-len(alive)-len(weak),'break a promise;',len(weak),'only change answers',weak); print('unnoticed:',alive)
