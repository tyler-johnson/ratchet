"""Breaks model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import os, sys, types
import model, sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
# what a verdict is, and when it is true
("            if X=='charter': ok=b['at']==last_change(ch)\n","            if X=='charter': ok=True\n","a charter verdict may name any block"),
("                ok=b['at'] in c; below=c.index(b['at'])+1 if ok else None","                ok=True; below=None","a verdict is judged on the base, whatever block it names"),
("ok=(b['rule'],b['kernel'],b['result'])==(rdig(ch,X),s.kv(ch),'open' if jd['open'] else 'closed')",'ok=True','every verdict is true'),
("ok=(b['rule'],b['kernel'],b['result'])==(rdig(ch,X),s.kv(ch),","ok=(b['rule'],0,b['result'])==(rdig(ch,X),0,",'truth ignores the kernel version'),
("ok=(b['rule'],b['kernel'],b['result'])==(rdig(ch,X),s.kv(ch),","ok=(None,b['kernel'],b['result'])==(None,s.kv(ch),",'truth ignores the rule'),
("                jd=s.judge(p,r,ch,below,None,True); s.ownbare[j]=jd['bare']","                jd=s.judge(p,r,ch,below,None,False); s.ownbare[j]=jd['bare']",'verdicts judge the rule with its certified terms'),
("b['result'] in('open','closed') and","True and","any result reads"),
# which verdicts are current where counted
("    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below,s.ord)['open']","    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below,None)['open']","the orderer judges its own block"),
("        keep=s.ord; s.ord=s.vo(s.seat_of(n))\n        try: c=super().charter_block(n)","        keep=s.ord; s.ord=None\n        try: c=super().charter_block(n)","the charter's orderer judges its own block"),
("if js: r=s.reach[js[0]]&~(1<<js[0]); return (p,r,s.line(r),h,s.vo(s.seat_of(js[0])))","if js: r=s.reach[js[0]]&~(1<<js[0]); return (p,r,s.line(r),h,None)","a landed judgment forgets the orderer"),
(' or not s.true(j) or not ruled and not s.ownbare[j]: continue',' or not ruled and not s.ownbare.get(j): continue','false verdicts count'),
('            at=s.onto(p,R,ch,below); path=s.path(ch)','            at=s.onto(p,R,ch,below); path=s.path(ch); at=None','verdicts on any block count'),
("        if jd['open' if ruled else 'bare']:\n","        if jd['open']:\n","bare counts only where ruled is open"),
("        if X=='charter': return last_change(ch)\n        if X not in ch.pins: return None\n        c=s.chain(R,X,ch)[0]\n        if below is not None: return c[below-1]","        if X=='charter': return last_change(ch)\n        if X not in ch.pins: return None\n        c=s.chain(R,X,ch)[0]\n        if below is not None: return c[-1]","a landing counts verdicts on the head"),
("        return next((x for x in c[::-1] if root_of(s.manifest(x))==s.E[p].body['base']),None)","        return c[-1]","where nothing lands, verdicts on the head"),
("            L=s.live(s.line(s.reach[p]))&s.live(ch)\n            for j in bits(R):","            L=s.live(ch)\n            for j in bits(R):","judges admitted after the proposal count"),
("            L=s.live(s.line(s.reach[p]))&s.live(ch)\n            for j in bits(R):","            L=s.live(s.line(s.reach[p]))\n            for j in bits(R):","ended judges count"),
("                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue","                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)<1: continue","closing verdicts count"),
("                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue","                if v in gone or v not in L or s.level(j,R,ch)!=2: continue","judges out of range count"),
("gone=s.apart(ap,p,ch,E)|(frozenset([orderer]) if orderer is not None else frozenset())","gone=(frozenset([orderer]) if orderer is not None else frozenset())","apart ignored for judges"),
("                V.add(v); used.add(j)","                V.add(s.E[j].under); used.add(j)","every share a judge"),
("        return s.count(*s.graph(R,ch),V,gone)>=r[2]","        return len(V)>=r[2]","judges counted as seats, not by paths"),
("        if not s.holds(r[4],p,R,ch,Jd,ruled): return False\n","","certified ignores its rule"),
("        if r[0]!='certified': return super().holds(r,p,R,ch,Jd,ruled)\n        if not","        if r[0]!='certified': return super().holds(r,p,R,ch,Jd,ruled)\n        return s.holds(r[4],p,R,ch,Jd,ruled)\n        if not","certified needs no verdicts"),
("    return strip(r[4]) if r[0]=='certified' else r","    return r","verdicts sign the rule with its certified terms"),
("    if r[0]=='changes': return r[:3]+(strip(r[3]),)\n","","strip misses changes"),
# the rule language, adoption, entries
("def counted(r): return counted(r[4]) if r[0]=='certified' else _counted(r)","def counted(r): return set() if r[0]=='certified' else _counted(r)","approvals under certified sponsor nobody"),
("        if s.bo is not None: gone.add(s.bo)\n","","adoption keeps the orderer among the judges"),
("        return s.count(E,roots,{s.vo(x) for x in live if within(x) and 'verdict' in s.grants[x]['acts']},frozenset(gone))>=t","        return True","adoption ignores certified"),
("{s.vo(x) for x in live if within(x) and 'verdict' in s.grants[x]['acts']}","{s.vo(x) for x in live if within(x)}","adoption counts judges who may not judge"),
# draft 2
("            if x[0]=='certified': walk(x[4])\n","","adoption's walk skips certified"),
("    while c.up is not None and not c.change: c=c.up\n","","a charter verdict names the charter in force, checkpoints included"),
('        if s.impl is not None and s.kv(ch) not in s.impl: s.memo[key]=out; return out','        pass',"a kernel judges versions it doesn't implement"),
("return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),s.vo(s.grants[actor]['path'][0]))['open']","return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),None)['open']","an act is permitted with the actor among its judges"),
("return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),s.vo(s.grants[actor]['path'][0]))['open']","return s.judge(p,R,ch,None,s.vo(s.grants[actor]['path'][0]))['open']","an act is permitted on the base"),
# draft 3
("                if any(rdig(c,X)!=b['rule'] or s.kv(c)!=b['kernel'] for c in path[path.index(cv):]): continue    # the whole span\n","","rule and version compared only where signed and counted"),
(' or not ruled and not s.ownbare[j]: continue'," or not ruled and b['result']!='open': continue",'bare counts by the signed result'),
("            if name=='kernel' and to is not None and not(kernel_ok(to) and to[1] in s.kernels): return None","            pass","any version may be named"),
("        if s.badk: s.E.append(None); s.reach.append(0); return None","        pass","a genesis may name an unlisted version"),
("J.EXACT=J.EXACT+('kernel',)","J.EXACT=J.EXACT","kernel is a free name"),
("        return X in ch.pins and not s.chain(R,X,ch)[1]","        return X in ch.pins","an act is permitted on a halted commons"),
("        if 'order' not in g['acts'] or not g['sound']","        if not g['sound']","an act is permitted to a key without order"),
(" or any(s.cuts(q,R,ch) for q in path): return False",": return False","an act is permitted to a revoked key"),
("        if v and v[2] and s.impl is not None and s.kv(s.line(r)) not in s.impl: s.unknown.add(n)","        pass","a report a kernel cannot judge is unmatched, not held"),
('s.truth[j]=None; return None         # unknown here','s.truth[j]=False; return False         # unknown here','a verdict a kernel cannot judge is false'),
# draft 4
('        lo=s.left_out(evs,X,h,ch)\n','        lo=False\n','a pin forgives a left-out change of the rule or version'),
("        if any(J is None or J!='held' and not J['open'] for _,J in js): return True\n",'        if any(J is None for _,J in js): return True\n','a pin forgives what it knew'),
('for c in [cj]+left): continue','for c in [cj]): continue','a pin judges again only under a rule certified at the report'),
('            if not changed or not any(','            if not left or not any(','a pin judges again past a checkpoint'),
('            if not forced: out.append((j,s.judge(p,Rs,ch_,h,s.vo(s.seat_of(j))))); continue','            if not forced: out.append((j,s.judge(p,Rs,ch_,h,None))); continue','a pin judges again with the maker among the judges'),
(' and all(a<b for a,b in zip(ks,ks[1:]))','',"genesis's list need not rise"),
("        if set(b)!=set(VERDICT) or s.E[b['p']].kind!='proposal': return False","        if s.E[b['p']].kind!='proposal': return False",'a verdict may carry other fields'),
("        ok_at=b['at']==G or isinstance(b['at'],int) if",'        ok_at=True if','a charter at need not be an event'),
("s.E[p].body['commons']=='charter' and isinstance(e.body['at'],int): out.add(e.body['at'])","isinstance(e.body['at'],int): out.add(e.body['at'])",'any at that is an event id is a reference'),
(" and b['kernel']>=0",'',"a verdict's kernel may be negative"),
("            and (b['rule'] is None or isinstance(b['rule'],str))",'            and True',"a verdict's rule may be anything"),
('        if path[0][1]!=G and not (R>>path[0][1])&1 or any(not (R>>q)&1 for q in path[1:]): return False','        pass','an act is permitted to an actor seated elsewhere'),
('            if s.impl is not None and s.kv(ch) not in s.impl: s.truth[j]=None; return None','            pass','truth under a version a kernel lacks is decided anyway'),
('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=sum(1<<e_ for e_ in bits(pin.reach&~(1<<pin.at)) if not (s.reach[e_]>>j)&1); ch_=s.line(Rs)',"a pin judges again over all it knew that didn't reach the report"),
('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=(s.reach[j]&~(1<<j))|changed[0].reach; ch_=s.line(Rs)','a pin judges again as if synced with the first left-out block only'),
("        return 'held' if lo=='held' else 'unmatched' if lo else st","        return 'unmatched' if lo else st",'a re-judgment a kernel cannot make unmatches'),
('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=(s.reach[j]&~(1<<j))|left[-1].reach; ch_=s.line(Rs)','a pin judges again as if synced with trailing checkpoints too'),
("            if lo is True or any(not s.valid[j][2] or not s.valid[j][1] for j in evs if j not in s.unknown): return 'unmatched'\n",'','held comes before unmatched'),
('if not (c.reach>>j)&1]\n            changed=','if not any((c.reach>>e)&1 for e in evs)]\n            changed=','a block holding another report shields it'),
("            if J not in (None,'held'): out|=set(J['mark'])\n",'            pass\n',"a block's marks leave out its pin judgments"),
('if not (c.reach>>j)&1]\n            changed=',']\n            changed=','every charter block before the pin is left out'),
('                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)','                out.append((j,None)); continue\n                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)','without the block before in the synced set, a report is unmatched'),
('        return next((c for c in s.path(ch)[1:] if X in c.pins and b in s.back(c.pins[X])),None)','        return next((c for c in s.path(ch)[1:] if X in c.pins and len(s.back(c.pins[X]))>len(s.back(b))-1),None)','the first pin of any block at that height'),
("            if c[:len(st)]==st: continue                                                  # Rs's own chain goes past the pin\n",'            continue\n','other commons at their heads in the synced set'),
('            out[(Rs,Y)]=(st[:held[-1]+1],False)','            out[(Rs,Y)]=(st,False)','other commons settled past what the set holds'),
("            finally: s.forced,s.memo=keepf,keep","            finally: s.forced,s.memo={},keep","a nested re-judgment drops the outer one's settled chains"),
('        for i,d in s.obligations(p,R,ch,below).items():','        for i,d in s.obligations(p,R,ch).items():','standing obligations from blocks above a report'),
("def need(e): return 'verdict' if e.kind=='verdict' else _need(e)","def need(e): return 'rule' if e.kind=='verdict' else _need(e)","verdicts need only rule"),
]
# Deleted as equivalent, each argued in docs/verdicts.md section 12: a verdict's cut including itself (the judged
# decision reads no verdicts); counting only where the judged decision holds (the decision implies it); certified's own
# depth check (its rule is checked deeper still); verdicts as sponsors (no ruling has that action).
# Later drafts: bare matching on ruled marks, and the kernel entry's shape (the list checks it again).
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
    n=int(sys.argv[1]) if len(sys.argv)>1 else 100; alive=[]; by={}
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); mod.__file__=__file__.replace('mutants.py','model.py'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try:
            sc=[k for k,v in sim.scenarios(mod.Model) if not v]
            f=sim.check(mod.Model,n,5) if not sc else {}
        except Exception as x: sc=[]; f={type(x).__name__:str(x)[:60]}
        if not sc and not f: alive.append(name)
        by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
    for k,v in by.items(): print('%-55s %s'%(k,v))
    print(len(M),'mutants:',len(M)-len(alive),'caught; unnoticed:',alive)
