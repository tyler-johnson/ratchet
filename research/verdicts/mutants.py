"""Breaks model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import os, sys, types
import model, sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
JSRC=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','judging','model.py')).read()
LOADJ="exec(compile(open(_p).read(),_p,'exec'),J.__dict__)"
BSRC=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','blocks','model.py')).read()
LOADB="exec(compile(open(_p).read(),_p,'exec'),B.__dict__)"
def bm(a,b,name):
    """A mutant of the blocks model's code, as the judging model this model loads loads it."""
    assert BSRC.count(a)==1,(BSRC.count(a),name)
    return jm(LOADB,"exec(compile(open(_p).read().replace(%r,%r),_p,'exec'),B.__dict__)"%(a,b),name)
def jm(a,b,name):
    """A mutant of the judging model's code, as this model loads it."""
    assert JSRC.count(a)==1,(JSRC.count(a),name)
    return (LOADJ,"exec(compile(open(_p).read().replace(%r,%r),_p,'exec'),J.__dict__)"%(a,b),name)
M=[
# what a verdict is, and when it is true
("            if X=='charter': ok=b['at']==last_change(ch)\n","            if X=='charter': ok=True\n","a charter verdict may name any block"),
("                ok=b['at'] in c; below=c.index(b['at'])+1 if ok else None","                ok=True; below=None","a verdict is judged on the base, whatever block it names"),
("s.tbr[j]=(b['rule'],b['kernel'])==(rdig(ch,X),s.kv(ch)); ok=s.tbr[j] and b['result']==('open' if jd['open'] else 'closed')","s.tbr[j]=True; ok=True",'every verdict is true'),
("s.tbr[j]=(b['rule'],b['kernel'])==(rdig(ch,X),s.kv(ch));","s.tbr[j]=(b['rule'],0)==(rdig(ch,X),0);",'truth ignores the kernel version'),
("s.tbr[j]=(b['rule'],b['kernel'])==(rdig(ch,X),s.kv(ch));","s.tbr[j]=(None,b['kernel'])==(None,s.kv(ch));",'truth ignores the rule'),
("; jd=s.ruled_call(s.judge,p,r,ch,below,None,True); s.ownruled[j]=jd['open']; s.ownbare[j]=jd['bare']","; jd=s.ruled_call(s.judge,p,r,ch,below,None,False); s.ownruled[j]=jd['open']; s.ownbare[j]=jd['bare']",'verdicts judge the rule with its certified terms'),
("b['result'] in('open','closed') and","True and","any result reads"),
# which verdicts are current where counted
("    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below,s.ord)['open']","    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below,None)['open']","the orderer judges its own block"),
("        keep=s.ord; s.ord=s.vo(s.seat_of(n))\n        try: c=super().charter_block(n)","        keep=s.ord; s.ord=None\n        try: c=super().charter_block(n)","the charter's orderer judges its own block"),
('    def ctx_of(s,p,ev): return super().ctx_of(p,ev)+(s.vo(s.seat_of(ev)),)','    def ctx_of(s,p,ev): return super().ctx_of(p,ev)+(None,)','a landed judgment forgets the orderer'),
("                t=s.true(j)\n                if ruled:","                t=s.true(j) is not None\n                if ruled:",'false verdicts count'),
('            at=s.onto(p,R,ch,below); path=s.path(ch)','            at=s.onto(p,R,ch,below); path=s.path(ch); at=None','verdicts on any block count'),
("        if jd['open'] is not False:\n","        if s.ruled_call(s.judge,p,R,getattr(ch,'real',ch),below,None,True)['open']:\n",'bare counts only where ruled is open'),
("        if X=='charter': return last_change(ch)\n        if X not in ch.pins: return None\n        c=s.chain(R,X,ch)[0]\n        if below is not None: return c[below-1]","        if X=='charter': return last_change(ch)\n        if X not in ch.pins: return None\n        c=s.chain(R,X,ch)[0]\n        if below is not None: return c[-1]","a landing counts verdicts on the head"),
("        return next((x for x in c[::-1] if root_of(s.manifest(x))==s.E[p].body['base']),None)","        return c[-1]","where nothing lands, verdicts on the head"),
("            L=s.live(s.line(s.reach[p]))&s.live(ch)\n            for j in bits(R):","            L=s.live(ch)\n            for j in bits(R):","judges admitted after the proposal count"),
("            L=s.live(s.line(s.reach[p]))&s.live(ch)\n            for j in bits(R):","            L=s.live(s.line(s.reach[p]))\n            for j in bits(R):","ended judges count"),
("                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue","                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)<1: continue","closing verdicts count"),
("                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue","                if v in gone or v not in L or s.level(j,R,ch)!=2: continue","judges out of range count"),
("gone=s.apart(ap,p,ch,E)|(frozenset([orderer]) if orderer is not None else frozenset())","gone=(frozenset([orderer]) if orderer is not None else frozenset())","apart ignored for judges"),
("                V.add(v); used.add(j)","                V.add(s.E[j].under); used.add(j)","every share a judge"),
('        if s.count(*E,V,gone)>=r[2]: n=True','        if len(V)>=r[2]: n=True','judges counted as seats, not by paths'),
('        inner=s.holds(r[4],p,R,ch,Jd,ruled)\n        if inner is False: return False\n','        inner=True\n','certified ignores its rule'),
('        inner=s.holds(r[4],p,R,ch,Jd,ruled)\n','        return s.holds(r[4],p,R,ch,Jd,ruled)\n        inner=None\n','certified needs no verdicts'),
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
('    def can_judge(s,ch): return s.impl is None or s.kv(ch) in s.impl','    def can_judge(s,ch): return True',"a kernel judges versions it doesn't implement"),
("return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),s.vo(s.grants[actor]['path'][0]))['open']","return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),None)['open']","an act is permitted with the actor among its judges"),
("return s.judge(p,R,ch,len(s.chain(R,X,ch)[0]),s.vo(s.grants[actor]['path'][0]))['open']","return s.judge(p,R,ch,None,s.vo(s.grants[actor]['path'][0]))['open']","an act is permitted on the base"),
# draft 3
("                if any(rdig(c,X)!=b['rule'] or s.kv(c)!=b['kernel'] for c in path[path.index(cv):]): continue    # the whole span\n","","rule and version compared only where signed and counted"),
('                    if t is None: continue\n                    if not s.tbr.get(j):',"                    if not t or b['result']!='open': continue\n                    if not s.tbr.get(j):",'bare counts by the signed result'),
("            if name=='kernel' and to is not None and not(kernel_ok(to) and to[1] in s.kernels): return None      # a version the ledger doesn't list",'            pass','any version may be named'),
("        if s.badk: s.E.append(None); s.reach.append(0); return None","        pass","a genesis may name an unlisted version"),
("J.EXACT=J.EXACT+('kernel',)","J.EXACT=J.EXACT","kernel is a free name"),
("        return X in ch.pins and not s.chain(R,X,ch)[1]","        return X in ch.pins","an act is permitted on a halted commons"),
("        if 'order' not in g['acts'] or not g['sound']","        if not g['sound']","an act is permitted to a key without order"),
(" or any(s.cuts(q,R,ch) for q in path): return False",": return False","an act is permitted to a revoked key"),
("        if v and v[2] and not s.cross(n) and s.impl is not None and s.kv(s.line(r)) not in s.impl: s.unknown.add(n)","        pass","a report a kernel cannot judge is unmatched, not held"),
('s.truth[j]=None; return None         # unknown here','s.truth[j]=False; return False         # unknown here','a verdict a kernel cannot judge is false'),
# draft 4
jm('        lo=s.left_out(evs,X,h,ch)\n        if a is False','        lo=False\n        if a is False','a pin forgives a left-out change of the rule or version'),
jm("        c=OR(True if J is None else False if J=='held' else NOT(J[k]) for _,J in js)",'        c=OR(True if J is None else False for _,J in js)','a pin forgives what it knew'),
# draft 25 (P250): retired, a pin judges again whatever the rule: 'a pin judges again only under a rule certified at the report'
bm('            changed=[c for c in left if s.cchange(c)]','            changed=left','a pin judges again past a checkpoint'),
bm('            J_=lambda p=p,Rs=Rs,ch_=ch_,j=j: s.rjudge(p,Rs,ch_,h,j,kind)','            J_=lambda p=p,Rs=Rs,ch_=ch_,j=j: s.jd(p,Rs,ch_,h,False,(None,False),kind)','a pin judges again with the maker among the judges'),
(' and all(a<b for a,b in zip(ks,ks[1:]))','',"genesis's list need not rise"),
("        if set(b)!=set(VERDICT) or s.E[b['p']].kind!='proposal': return False","        if s.E[b['p']].kind!='proposal': return False",'a verdict may carry other fields'),
("        ok_at=b['at']==G or isinstance(b['at'],int) if",'        ok_at=True if','a charter at need not be an event'),
("s.E[p].body['commons']=='charter' and isinstance(e.body['at'],int): out.add(e.body['at'])","isinstance(e.body['at'],int): out.add(e.body['at'])",'any at that is an event id is a reference'),
(" and b['kernel']>=0",'',"a verdict's kernel may be negative"),
("            and (b['rule'] is None or isinstance(b['rule'],str))",'            and True',"a verdict's rule may be anything"),
('        if path[0][1]!=G and not (R>>path[0][1])&1 or any(not (R>>q)&1 for q in path[1:]): return False','        pass','an act is permitted to an actor seated elsewhere'),
('            if s.impl is not None and s.kv(ch) not in s.impl: s.truth[j]=None; return None','            pass','truth under a version a kernel lacks is decided anyway'),
bm('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=sum(1<<e_ for e_ in bits(pin.reach&~(1<<pin.at)) if not (s.reach[e_]>>j)&1); ch_=s.line(Rs)',"a pin judges again over all it knew that didn't reach the report"),
bm('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=(s.reach[j]&~(1<<j))|changed[0].reach; ch_=s.line(Rs)','a pin judges again as if synced with the first left-out block only'),
jm("        return 'held' if lo=='held' else UNK if lo is UNK else 'matched'","        return 'unmatched' if lo=='held' else UNK if lo is UNK else 'matched'",'a re-judgment a kernel cannot make unmatches'),
bm('            Rs=(s.reach[j]&~(1<<j))|changed[-1].reach; ch_=s.line(Rs)','            Rs=(s.reach[j]&~(1<<j))|left[-1].reach; ch_=s.line(Rs)','a pin judges again as if synced with trailing checkpoints too'),
jm("        if a is False or lo is True: return 'unmatched'\n        if held: return UNK if lo is UNK or a is UNK else 'held'\n","        if held: return UNK if lo is UNK or a is UNK else 'held'\n        if a is False or lo is True: return 'unmatched'\n",'held comes before unmatched'),
bm('if not (c.reach>>j)&1]\n            changed=','if not any((c.reach>>e)&1 for e in evs)]\n            changed=','a block holding another report shields it'),
jm("            if J not in (None,'held'): out|=marks(J)\n",'            pass\n',"a block's marks leave out its pin judgments"),
bm('if not (c.reach>>j)&1]\n            changed=',']\n            changed=','every charter block before the pin is left out'),
bm('                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)','                out.append((j,None)); continue\n                forced[(Rs,X)]=(s.back(pin.pins[X])[:h],False)','without the block before in the synced set, a report is unmatched'),
bm('        return next((c for c in s.path(ch)[1:] if X in c.pins and b in s.back(c.pins[X])),None)','        return next((c for c in s.path(ch)[1:] if X in c.pins and len(s.back(c.pins[X]))>len(s.back(b))-1),None)','the first pin of any block at that height'),
bm("            if c[:len(st)]==st: continue                                                  # Rs's own chain goes past the pin\n",'            continue\n','other commons at their heads in the synced set'),
bm('            out[(Rs,Y)]=(st[:held[-1]+1],False)','            out[(Rs,Y)]=(st,False)','other commons settled past what the set holds'),
# Deleted as equivalent, in drafts 26 and 28 (both with the blocks below read at the pin): "a nested re-judgment drops the
# outer one's settled chains". A report's judgments at its pin are made only after its own-reach check (below_differs) has
# read every block below it as final, with rulings, bare and with the line as it is, and each of those statuses is kept
# once fixed (P258); so a block below is never first judged inside the report's forced judgment, no judgment at a pin
# nests in another's forced memory, and what the outer one's chains would lose is never read. Draft 27, without that
# reading, had it back and caught by A143's replay on a fresh model, the upper block first.
# draft 12: bare, the blocks below are read bare too
jm('        lo=s.left_out(evs,X,h,ch)\n        if a is False','        lo=s.left_out(evs,X,h,ch) if not s.BARE else False\n        if a is False',"a bare status forgives the pin's re-judgments"),
('        keep=s.ord; s.ord=s.vo(s.seat_of(n)); r=s.reach[n]&~(1<<n)','        keep=s.ord; s.ord=s.vo(s.seat_of(n)) if not s.BARE else None; r=s.reach[n]&~(1<<n)','a report matched bare with its maker among the judges'),
("def need(e): return 'verdict' if e.kind=='verdict' else _need(e)","def need(e): return 'rule' if e.kind=='verdict' else _need(e)","verdicts need only rule"),
# draft 13: verdicts, versions, pins and makers on the bare line. Retired: standing obligations from blocks above a
# report, bare standing obligations and carrying out from the ruled statuses below, one-way and carried-out marks;
# they live in judging's model now and run with its mutants
("        if any(rdig(c,X)!=b['rule'] or s.kv(c)!=b['kernel'] for c in path[path.index(cv):]): continue","        if any(rdig(getattr(c,'real',c),X)!=b['rule'] or s.kv(getattr(c,'real',c))!=b['kernel'] for c in path[path.index(cv):]): continue",'bare, a verdict current on the rule and version in force with rulings'),
("        if X=='charter': return last_change(ch)","        if X=='charter': return last_change(getattr(ch,'real',ch))",'bare, a charter verdict names the last change with rulings'),
bm('            changed=[c for c in left if s.cchange(c)]',"            changed=[c for c in left if s.E[c.at].body['change']]",'bare, a left-out change in force only with rulings is judged again'),
('    def kv(s,ch): return kver(ch,s.kernels[0])',"    def kv(s,ch): return kver(getattr(ch,'real',ch),s.kernels[0])",'bare, the version in force with rulings'),
# draft 14: what a verdict names, read on the bare line; acts bare
(" or s.phantom(path[0]): return False   # bare,",": return False   # bare,","bare, an act permitted to a seat only a ruling set"),
# draft 15: a verdict judged by what a charter ruling changed is unknown bare
("        if not s.BARE or s.HALF: return False\n        key=('vunk',j)","        return False\n        key=('vunk',j)",'bare, a verdict judged by what a ruling changed counts as it was signed'),
("        if not s.BARE or s.HALF: return False\n        key=('vunk',j)","        if s.BARE and not s.HALF: return True\n        if not s.BARE or s.HALF: return False\n        key=('vunk',j)",'bare, every verdict is unknown'),
("        elif X=='charter': out=a!=G and a in s.blocks and (s.inforce(s.blocks[a]) is not True or bool(s.differs(a,'full')))","        elif X=='charter': out=False",'bare, a charter verdict naming a change not in force bare is known'),
("        else: out=any(cv.state.get(k)!=t.state.get(k) for k in ('rule/'+X,'kernel')) or",'        else: out=False and','bare, a verdict under a rule or version a ruling changed is known'),
('        else: n=UNK if Vu and s.count(*E,V|Vu,gone)>=r[2] else False','        else: n=False','bare, a verdict whose currency is unknown counts for nothing'),
('        else: n=UNK if Vu and s.count(*E,V|Vu,gone)>=r[2] else False','        else: n=UNK if Vu else False','bare, an unknown verdict leaves a count unknown though all of them would fall short'),
jm("        return 'held' if lo=='held' else UNK if lo is UNK else 'matched'","        return 'held' if lo=='held' else 'unmatched' if lo is UNK else 'matched'",'bare, a re-judgment at a pin whose result is unknown unmatches'),
("                if js: return s.lowest(js) if st=='matched' else st","                if js and st!='held': return s.lowest(js) if st=='matched' else st",'a kernel lacking a version passes over a held block naming the proposal'),
# draft 16: unknown is exact
("s.ownbare[j]=jd['bare'] if X=='charter' or s.ruled_call(s.on_bare_chain,j) else UNK","s.ownbare[j]=jd['bare']","bare, a verdict's judged decision read onto a block bare isn't on its chain"),
("(s.inforce(s.blocks[a]) is not True or bool(s.differs(a,'full')))","(s.inforce(s.blocks[a]) is not True and bool(s.differs(a,'full')))",'bare, a charter verdict naming a change in force bare is known, whatever its charter there'),
("            if st in('matched','held') or st is UNK:\n","            if st=='matched' or st is UNK or st=='held' and not s.BARE:\n",'a kernel lacking a version passes over a block held only bare'),
jm('        for _,J in s.own_pinned(evs,X,h,ch,kind)+s.pin_judgments(evs,X,h,ch,kind):\n','        for _,J in s.own_pinned(evs,X,h,ch)+s.pin_judgments(evs,X,h,ch):\n',"a block's marks with the line as it is take its pin's re-judgment bare"),
# draft 17: the judgment against which marks are found, and the listed known tests
("        own=s.ownhalf if s.HALF else s.ownbare\n","        own=s.ownbare\n",'half mode reads a verdict\'s judged decision on the bare line'),
("                if v in gone or v not in L or not inside(v) or s.level(j,R,ch)!=2: continue","                if v in gone or not inside(v) or s.level(j,R,ch)!=2 or (ruled or not(s.vunknown(j) or own.get(j) is UNK or jd['open'] is UNK)) and v not in L: continue",'bare, an unknown verdict from a voice not live where the proposal was made counts as unknown'),
# draft 18: a verdict's own reach in the mark (A268)
("        if out['open']!=out['bare']:\n            vm=s.verdict_marks","        if False:\n            vm=s.verdict_marks","a differing decision names no verdict's own reach"),
('        cert=lambda c,f=s.rules:',"        if s.twin(ch) is UNKLINE and kind=='full': return set()\n        cert=lambda c,f=s.rules:","on an unknown line no verdict adds its own reach's mark"),
("            for J_ in ([s.ruled_call(s.judge,c[0],c[1],c[2],c[3],None,True)] if kind=='full' else [])+[",'            for J_ in []+[','verdict marks only of the judged decision where marks are found'),
# draft 19: a verdict false only by its result (A275)
("                    if not t and (s.HALF or own[j] is True and s.ownruled[j] is True): continue","                    if not t: continue","bare, a verdict false only by its result never counts"),
("                    if not t and (s.HALF or own[j] is True and s.ownruled[j] is True): continue    # it signed closed onto a decision open both ways\n                    if not t or s.vunknown(j)","                    if not t and s.HALF: continue\n                    if s.vunknown(j)","bare, a verdict's truth reads its block, rule and version only"),
("                    if not t and (s.HALF or own[j] is True and s.ownruled[j] is True): continue","                    if not t and s.HALF: continue\n                    if not t: Vu.add(v); uu.add(j); continue","bare, a verdict false only by its result is unknown though its judged decision is the same both ways"),
# draft 20: a verdict false with rulings only by what a ruling changed (A279, A280), and every verdict's own reach in the
# mark (A281, A286). Draft 19's two mutants of the verdict marks went with the code they changed: only true verdicts on an
# unknown line is now the first below, only true verdicts anywhere
("            if not s.tbr.get(j) and (kind!='full' or s.bare_call(s.bare_tbr,j) is False): continue","            if not s.true(j): continue","the verdict marks of true verdicts only"),
("            if not s.tbr.get(j) and (kind!='full' or s.bare_call(s.bare_tbr,j) is False): continue","            if False: continue","the verdict marks of every verdict, true but for its result or not"),
("            if not s.tbr.get(j) and (kind!='full' or s.bare_call(s.bare_tbr,j) is False): continue","            if not s.tbr.get(j): continue","no verdict false with rulings only by what a ruling changed brings its marks"),
("        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))): return set()",'        if not cert(ch): return set()','verdict marks only where the rule with rulings has a certified term'),
("        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))): return set()",'        pass','verdict marks wherever a verdict is on the proposal'),
("                out|=s.closure(J_)","                out|=set(J_['mark'])","verdict marks without their judged decision's states"),
("                        if s.HALF or s.bare_tbr(j) is False: continue","                        continue","bare, a verdict false with rulings by its block, rule or version is known not to count"),
("                        if s.HALF or s.bare_tbr(j) is False: continue","                        if s.HALF: continue","bare, a verdict false with rulings by its block, rule or version is unknown, false both ways or not"),
("        if (b['rule'],b['kernel'])!=(rdig(t,X),s.kv(t)): return False","        if b['kernel']!=s.kv(t): return False","bare, a false verdict's rule isn't compared on the bare line"),
("        if (b['rule'],b['kernel'])!=(rdig(t,X),s.kv(t)): return False","        if b['rule']!=rdig(t,X): return False","bare, a false verdict's version isn't compared on the bare line"),
("        return X in t.pins and b['at'] in s.bare_call(s.chain,r,X,t)[0]","        return True","bare, a false verdict's block isn't compared on the bare line"),
("        if X=='charter': return b['at']==last_change(t)","        if X=='charter': return True","bare, a false charter verdict's block isn't compared on the bare line"),
("                    if not t and (s.HALF or own[j] is True and s.ownruled[j] is True): continue","                    if not t and own[j] is True and s.ownruled[j] is True: continue","where marks are found, a verdict false only by its result is unknown"),
# draft 21: every own ruling in a verdict's own reach (P145), the certificate per verdict (P146), and the port's survivors
# (P150): their model mirrors, each caught by its world, A294 to A299 (the porter's N10, N12, N14, N23, N04, N17, N24)
("                out|=s.closure(J_)","                out|=set(J_['mark']).union(set(),*(m for _,_,m,_ in J_['states'].values()))","verdict marks without own rulings that change nothing in their own reach"),
jm("        marks=lambda J: s.closure(J) if every else set(J['mark'])","        marks=lambda J: set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values())) if every else set(J['mark'])","a block's every mark without the own rulings of its judgments"),
("        return UNK if x[4] else set(x[2])","        return UNK if x[3] else set(x[2])","bare, a certificate unknown only where a voice has no verdict that counts"),
("        return X in t.pins and b['at'] in s.bare_call(s.chain,r,X,t)[0]","        return b['at']==G or X in t.pins and b['at'] in s.bare_call(s.chain,r,X,t)[0]","bare, genesis on every bare chain, pinned or not"),
("        if t is UNKLINE: return UNK\n        if (b['rule'],b['kernel'])","        if t is UNKLINE: return False\n        if (b['rule'],b['kernel'])","bare, an unknown line in a verdict's own reach read as a known mismatch"),
("        if t is UNKLINE: return UNK\n        if (b['rule'],b['kernel'])","        if X!='charter' and j not in s.ownctx and X in s.ruled_call(s.line,r).pins: return False\n        if t is UNKLINE: return UNK\n        if (b['rule'],b['kernel'])","bare, a verdict onto a block off the chain with rulings known not to count"),
("                        if s.HALF or s.bare_tbr(j) is False: continue","                        if (s.ruled_call(s.bare_call,s.bare_tbr,j) if s.HALF else s.bare_tbr(j)) is False: continue","where marks are found, a verdict false by its block, rule or version is unknown"),
("            if not s.tbr.get(j) and (kind!='full' or s.bare_call(s.bare_tbr,j) is False): continue","            if not s.tbr.get(j) and s.bare_call(s.bare_tbr,j) is False: continue","where marks are found, verdict marks of verdicts false by their block, rule or version"),
("        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))): return set()","        if not cert(ch) and (kind!='full' or not (s.twin(ch) is not UNKLINE and cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c)))): return set()",'verdict marks gated without the unknown bare line'),
("        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))): return set()",'        if not cert(ch) and not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c)): return set()','where marks are found, verdict marks gated by the bare rule too'),
# draft 22: a judgment's closure (P152): the verdicts its rule reads, at any depth, in judging's code and in this model's
("                out|=s.closure(J_)","                out|=s.every_mark(J_)","verdict marks of their judged decisions' own part alone, one deep"),
jm("        marks=lambda J: s.closure(J) if every else set(J['mark'])","        marks=lambda J: s.every_mark(J) if every else set(J['mark'])","a block's every mark of its judgments' own part alone, one deep"),
jm('            if not got: got.append(call(lambda: s.closure(J_())))','            if not got: got.append(s.every_mark(J))',"a pin's re-judgment's closure its own part alone"),
jm("        else: out|=s.verdict_marks(p,R,ch,below,x,kind)\n","        else: pass\n","a closure without the verdicts its rule reads"),
jm("            for side in L[:2]:","            for side in ():","a landed judgment's closure without its sides' judgments"),
jm("            if p is not None: out|=s.closure(s.judge_at(s.ctx_of(p,ch.at),()))","            if p is not None: out|=s.every_mark(s.judge_at(s.ctx_of(p,ch.at),()))","the line's closure of each charter block's own part alone, one deep"),
# draft 23: the promise is single-ruling (P156): the verdict gate widened to any rule the line's charter blocks set,
# which would name A311's waiver that matters only beside a line ruling
("        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))): return set()","        if not cert(ch) and (kind!='full' or not cert(s.twin(ch),lambda p,c: s.bare_call(s.rules,p,c))) and (ch is UNKLINE or not any(c.state.get('rule/'+s.E[p].body['commons']) is not None and has_cert(c.state['rule/'+s.E[p].body['commons']][1]) for c in s.path(ch))): return set()",'verdict marks gated by any rule a charter block on the path sets'),
# draft 24: a report naming another commons' proposal is judged nowhere, adds no marks and is never held (section 6, A314)
("        if v and v[2] and not s.cross(n) and s.impl","        if v and v[2] and s.impl","a report naming another commons' proposal held"),
bm("            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue                 # another commons': judged nowhere","            if p is None or s.E[p].kind!='proposal': continue                 # another commons': judged nowhere","a report naming another commons' proposal judged again at its pin"),
jm("            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue\n            r=s.reach[j]&~(1<<j); out|=marks(","            if p is None or s.E[p].kind!='proposal': continue\n            r=s.reach[j]&~(1<<j); out|=marks(","a report naming another commons' proposal marking its block"),
# draft 25: a tightened rule binds like an oblige/ entry (P250, P251): the pin's re-judgment, now the blocks and judging
# models' code, whatever the rule; every rule on the span; verdict marks where any rule on the span has a certified term
bm("            if not changed: continue","            if not changed or not any(c.state.get('rule/'+X) is not None and 'certified' in repr(c.state['rule/'+X][1]) for c in [cj]+left): continue","a pin judges again only under a certified rule (round 4's H2)"),
jm("[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules]","[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules[-1:]]","only the rule in force where judged"),
("        cert=lambda c,f=s.rules: c is UNKLINE or any(has_cert(r[1]) for r in f(p,c) or ())","        cert=lambda c,f=s.rules: c is UNKLINE or any(has_cert(r[1]) for r in (f(p,c) or ())[-1:])","verdict marks gated by the rule in force alone"),
# draft 26, from round 1: unmatched first, from whatever is known (P257)
jm("        if a is False or lo is True: return 'unmatched'","        if a is False or lo is True and a is not UNK: return 'unmatched'","bare, a report unknown in its own reach never sunk at its pin (round 1's D1)"),
# K1 draft 2: a first pin under a version a kernel lacks (A777, P350)
("        return 'held' if out=='matched' and s.pin_lacks(X,b,ch) else out","        return out","a pin under a version a kernel lacks matches by version 2's pin rules"),
# K1 draft 3: a side held for a version a kernel lacks judges none, and the other side is kept (A800, P363)
jm("        if Lr==Lb=='held': out=s.held_judgment(below,x)","        if 'held' in (Lr,Lb): out=s.held_judgment(below,x)","a decision with one side held judges none either way"),
]
# Deleted for draft 18 as equivalent: every verdict counted either way adding its own reach's mark. Draft 20 makes every
# verdict true but for its result add it, its states' marks included (P142).
# Deleted for draft 13: a bare status reading the pin's re-judgments with rulings (the bare status is now the status in
# bare mode, and no longer reads left_out's bare flag), and a charter block's maker among its judges on the bare line (no
# world we could build tells it apart: a charter block valid with rulings has a certificate without its maker).
# Deleted as equivalent, each argued in docs/verdicts.md section 12: a verdict's cut including itself (the judged
# decision reads no verdicts); counting only where the judged decision holds (the decision implies it); certified's own
# depth check (its rule is checked deeper still); verdicts as sponsors (no ruling has that action).
# Later drafts: bare matching on ruled marks, and the kernel entry's shape (the list checks it again).
# Deleted for draft 22 as equivalent: verdict marks without the judged decision where marks are found (the half kind
# beside the full one): the full judged decision's closure holds the half one's wherever the line in its own reach
# differs bare, and is it where it doesn't (judging section 4, P152).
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
