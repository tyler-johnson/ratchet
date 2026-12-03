"""Breaks the checker in model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import os, sys, types
import model, sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
# draft 12: the bare certificate per verdict (P146)
# draft 13: the bare certificate over the bare rule's certified terms (P153), caught by A306
("            rbs=None if t_ is UNKLINE else s.bare_call(s.rules,p,t_) or ()","            rbs=None if t_ is UNKLINE else rules","bare, the certificate over the certified terms of the rule with rulings"),
("            rules=s.rules(p,ch) or (); a=set(); b=set(); t_=s.twin(ch)","            rules=(s.rules(p,ch) or ())[-1:]; a=set(); b=set(); t_=s.twin(ch)","the certificate over the rule in force alone, not every rule on the span"),
("                    x=s.bare_certified(t,p,R,ch,below,orderer)\n","                    x=s.bare_call(s.judges,t,p,R,t_,below,orderer); x=UNK if x[3] else set(x[2])\n","bare, a certificate unknown only where a voice has no verdict that counts"),
# the checking algorithm, step by step
("        if lid!=s.lid: raise Refused('other-ledger')\n","","genesis need not be the ledger's"),
("        if any(w[0][0]!=lid for w in evs): raise Refused('other-ledger')","        pass","events of another ledger"),
("        if ids!=sorted(set(ids)): raise Refused('not-canonical')","        pass","events in any order, or twice"),
("        if ids!=sorted(set(ids)): raise Refused('not-canonical')","        if len(ids)!=len(set(ids)): raise Refused('not-canonical')","events in any order"),
("        if s.limit is not None and len(evs)>s.limit: raise Refused('too-large')","        pass","no limit on size"),
("        if not qshape(q) or not(isinstance(ans,tuple) and len(ans)==5): raise Refused('malformed')","        if not(isinstance(ans,tuple) and len(ans)==3): raise Refused('malformed')","a question's form read only when it is answered"),
("        if unread: raise Refused('not-an-event',unread[0])\n","","bodies read only at admission"),
("        if unread: raise Refused('not-an-event',unread[0])\n","        if unread: raise Refused('malformed')\n","a body that doesn't read is malformed"),
("        if any(b not in s.store for b in base): raise Refused('no-base')","        pass","a base it doesn't hold"),
("        pool=dict(s.store) if base else {}; pool.update(new)","        pool=dict(s.store); pool.update(new)","a proof with no base read with what the checker holds"),
('        S=closure(pool,A,stab)-closure(pool,base,stab)','        S=closure(pool,A,stab)','a delta must list what the checker holds'),
("        if set(ids)-S: raise Refused('extra')\n","","events beyond the reach"),
("        if set(ids)-S: raise Refused('extra')\n","        if set(ids)-closure(pool,A): raise Refused('extra')\n","a delta may list what its base holds"),
("        if set(ids)-S: raise Refused('extra')\n        if S-set(ids): raise Refused('missing')\n        m,idx=s.rebuild(entries,kernels,pool,closure(pool,A,stab),stab)",'        m,idx=s.rebuild(entries,kernels,pool,set(pool),stab)','judged over everything listed and held'),
("            if k is None or sg!=sign(k,i): continue","            if k is None: continue","signatures unchecked"),
("            if not same:","            if False:","an event need not be its one encoding"),
("                if v is not None: st[i]='held'; held.add(v)\n","","a charter block it can't judge is refused, not held"),
("        if ch is None: raise Refused('two-lines')","        if ch is None: ch=m.line(m.reach[idx[A[0]]])","two lines judged on the first anchor's"),
("            if t is None or t not in {c.at for c in m.path(ch)}: raise Refused('off-line')","            pass","off the checker's line"),
("        if got!=ans: raise Refused('differs')","        if got[2:]!=ans[2:]: raise Refused('differs')","the answer's line and version unchecked"),
("        for i,w in new.items(): s.store.setdefault(i,w)","        pass","a checker keeps nothing it checked"),
('        got=answer(m,R,s.question(q,idx,stab),ids_of(m))',"        got=answer(m,R,s.question(q,idx,stab),ids_of(m)) if not(q[0]=='in' and q[1] in s.store) else (m.ids[ch.at],m.kv(ch),True,m.kv(m.twin(ch)),())",'an event it holds is in any reach'),
# admission in any order
('        for i in order(pool,S,s.rng,stab):','        for i in sorted(S,key=lambda i: (pool[i][0][7],i)):','admitted by claimed time'),
("        failed=sorted(i for i in S if st[i]=='failed')","        failed=[i for i in st if st[i]=='failed']","the first non-event admitted is named"),
("        failed=sorted(i for i in S if st[i]=='failed')\n        if failed: raise Refused('not-an-event',failed[0])\n        if held: raise Held(min(held))",
 "        failed=sorted(i for i in S if st[i]=='failed')\n        if held: raise Held(min(held))\n        if failed: raise Refused('not-an-event',failed[0])","held before a non-event"),
("            if any(st[r]!='event' for r in rs): st[i]='not' if any(st[r] in('not','failed') for r in rs) else 'held'; continue",
 "            if any(st[r] in('not','failed') for r in rs): st[i]='not'; continue","what cites a held block is checked"),
("    if not(isinstance(name,str) and name.startswith('ended/') and ended_ok(v)): return v","    return v","roots over the model's indices"),
("    if e.kind=='block' and b['commons']=='charter': b['root']=wire_root(m,n)\n","","a charter block's root as the model holds it"),
("    def rr(s,M,lo,hi,view): return","    def rr_(s,M,lo,hi,view): return","slice roots as the model holds them"),
# what an answer holds
("    return (bool(J['open']),kb(J['bare']) if J['bare'] is UNK else bool(J['bare']),ids(J['mark']),st,","    return (bool(J['open']),kb(J['bare']) if J['bare'] is UNK else bool(J['bare']),(),st,",'judgments without their marks'),
("    return (bool(J['open']),kb(J['bare']) if J['bare'] is UNK else bool(J['bare']),ids(J['mark']),st,","    return (bool(J['open']),bool(J['open']),ids(J['mark']),st,",'judgments without what they would have been'),
("st=tuple(sorted((i,code(a),code(b),ids(mk))","st=tuple(sorted((i,code(a),code(a),ids(mk))","states without what they would have been"),
("ids(J.get('cert',())),None if cb is None else ids(cb))",'(),())','judgments without their certificate'),
("tuple(sorted(I(x) for x in m.block_marks(R,X,bid,ch))))","())","a status without the block's marks"),
("    bst=m.bstatus(R,X,bid,ch)","    bst=st","a status without what it would have been"),
("None if Jp is None else enc(Jp,I),None if Jw is None else enc(Jw,I)))","None,None if Jw is None else enc(Jw,I)))","a status without its re-judgments at the pin"),
("None if Jp is None else enc(Jp,I),None if Jw is None else enc(Jw,I)))","None if Jp is None else enc(Jp,I),None))","a status without its own judgment as final"),
("def final_at(m,X,h,ch): return any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])","def final_at(m,X,h,ch): return True","everything final"),
("def final_at(m,X,h,ch): return any(X in c.pins and len(m.back(c.pins[X]))>h for c in m.path(ch)[1:])","def final_at(m,X,h,ch): return any(X in c.pins and len(m.back(c.pins[X]))>=h for c in m.path(ch)[1:])","final once the block below is pinned"),
("final_at(m,X,h,ch),on,","bid in m.chain(R,X,ch)[0],on,","final once on the chain"),
('    return (I(ch.at),m.kv(ch),res,','    return (None,m.kv(ch),res,',"an answer that doesn't name its line"),
('        Lr=m.landed_at(p,R,ch); Lb=','        Lr=None; Lb=','a landed proposal answered where it stands'),
("fin=X=='charter' or final_at(m,X,m.E[ev].body['height'],ch)",'fin=False','a landed decision never final'),
("fin=X=='charter' or final_at(m,X,m.E[ev].body['height'],ch)",'fin=True','a landed decision always final'),
('    def lowest(s,js): return min(js,key=s.ids.__getitem__)','    def lowest(s,js): return js[0]','the lowest id by arrival'),
("        res=(bool(t),truth_judgment(m,v,I))","        res=(bool(t),None)","a verdict's truth without the decision it states"),
("    else: res=bool(sub(q[1]))","    else: res=True","every event in every reach"),
("and not any(m.cuts(q,R,ch) for q in path) \\","\\","standing ignores cuts"),
(' and m.branch(g,R,ch) is None and not m.phantom(path[0])',' and not m.phantom(path[0])','standing ignores a branch'),
# a report naming another commons' proposal (held, judged again or marking its block: the verdicts and judging models'
# mutants since draft 15, caught by A314)
("        if not on_commons(m,j,X): reps.append((I(j),I(p),None,None,None)); continue","        if not on_commons(m,j,X): reps.append((I(j),None,None,None,None)); continue","another commons' proposal named as none"),
# a vouch's seat
("    elif kind=='vouch': b['seat']=g(b['seat'],False)","    elif kind=='vouch': b['seat']=g(b['seat'],True)","a vouch's seat a reference"),
("        if is_seat(x) and x[1]!=G and not(isinstance(x[1],int) and x[1]>=0 and (s.reach[n]>>x[1])&1): return False\n","","a vouch without its seat's block"),
# held, never branded
('    lack=sorted(v for v in {m.kv(ch),kvb(m,ch)} if v is not None and m.impl is not None and v not in m.impl)\n    if lack: raise Held(lack[0])','    pass','a kernel judges versions it lacks'),
("        if on_commons(m,j,X): out|=both(m.line(m.reach[j]&~(1<<j)))\n","        pass\n","a report under a version it lacks is judged anyway"),
("    for j,Jp in m.pin_judgments([j for j in evs if on_commons(m,j,X)],X,h,ch): out|=both(pin_line(m,j,X,ch))\n","","a re-judgment under a version it lacks is judged anyway"),
("        X=m.E[p].body['commons']; vs=chain_versions(m,p,R,ch)","        X=m.E[p].body['commons']; vs=set()","a decision passes over a block it can't judge"),
("        if t is None: raise Held(m.kv(m.line(m.reach[v]&~(1<<v))))\n","","a verdict whose truth it can't know is false"),
("        lacks(m,ch); X=m.E[p].body['commons']; Jd=None","        X=m.E[p].body['commons']; Jd=None","an act judged under a version it lacks"),
# subjects
("    if X=='charter' or X not in ch.pins or not any(j in m.valid and m.valid[j][0]==bid and m.E[j].body['commons']==X for j in bits(R)): raise Refused('no-subject')","    if X=='charter' or X not in ch.pins: raise Refused('no-subject')","a status of a block outside the reach"),
# what a reference is
("    return p is not None and p[0][1]=='proposal' and p[0][6].get('commons')=='charter'","    return False","a charter verdict's at is no reference"),
# draft 3
("    if kind in('proposal','block') and not rises(b['change']): return False","    pass","a change's names need not rise"),
("    return m.kv(ch) if t.admit(copy.deepcopy(e)) is not None else None","    return m.kv(ch)","held whatever else fails"),
("    return isinstance(x,str) and len(x)==16 and all(c in '0123456789abcdef' for c in x)","    return isinstance(x,str)","an id need only be text"),
("            if b in idx and (m is None or (own>>idx[b])&1): return ('seat',idx[b],name)","            return ('seat',G,name)","a seat read as genesis's"),
("    elif kind=='proposal' and b.get('commons')=='charter': b['change']=change(b['change'],True)","    elif kind=='proposal': b['change']=change(b['change'],True)","ended/ content on another commons names events"),
("    return (bool(ok),listed(m,g) if gr['sound'] else (),","    return (bool(ok),tuple(sorted(gr['acts'])) if gr['sound'] else (),",'capabilities sorted'),
# draft 4: the bare line in answers, landings both ways, seats as digests, the wire root
('    return (I(ch.at),m.kv(ch),res,kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))','    return (I(ch.at),m.kv(ch),res,m.kv(ch),())',"an answer that doesn't show the line bare"),
("        res=(side(Lr),side(Lb),() if Lr==Lb else","        res=(side(Lr),side(Lr),() if Lr==Lb else","a decision shows only its landing with rulings"),
("        res=(side(Lr),side(Lb),() if Lr==Lb else tuple(sorted(I(x) for x in m.landing_marks(p,R,ch))))","        res=(side(Lr),side(Lb),())","a decision whose landing differs bare names no marks"),
('        res=(m.level(q[1],R,ch),kb(m.bare_level(q[1],R,ch)))','        res=(m.level(q[1],R,ch),m.level(q[1],R,ch))','a level shown the same bare'),
("    out=[]; walk(x[1],x[2],x[4],x[5],x[6],lambda y,ref: out.append(y) if ref else None,cv_enc(pool,x),lambda y,ref: out.append(y) if ref and y not in stab else None); return out","    out=[]; walk(x[1],x[2],x[4],x[5],x[6],lambda y,ref: out.append(y) if ref else None,cv_enc(pool,x),lambda y,ref: None); return out","a grant is never a reference"),
("idroot(s,new)==e.wire[0][6]['root'] else None","idroot(s,new)==b['root'] else None","the root read from the body admission rewrote"),
# draft 5: held both ways, acts bare, where it stands both ways, seats from the event's own reach
('    for h,bid in chain_needs(m,p,R,ch)+bw: out|=','    for h,bid in chain_needs(m,p,R,ch): out|=','a decision walks only the chain with rulings for its versions'),
('    if m.twin(ch) is not UNKLINE: return side_versions(m,X,bid,h,R,ch)|m.bare_call(side_versions,m,X,bid,h,R,m.twin(ch))','    if m.twin(ch) is not UNKLINE: return side_versions(m,X,bid,h,R,ch)','a status needs only the first reports with rulings'),
('        pb=m.bare_permits(p,R,g); res=(bool(m.permits(p,R,g)),Jd,None if pb is UNK else bool(pb))','        pb=m.bare_permits(p,R,g); res=(bool(m.permits(p,R,g)),Jd,bool(m.permits(p,R,g)))','an act the same bare'),
("            if ev is None: return ('judged',None,False,enc(m.judge(p,R,ch,None,None,False,True),I))","            if ev is None: return ('judged',None,False,enc(m.judge(p,R,ch,None,None,False,False),I))","where it stands, the half with rulings sees the landing"),
("            if b in idx and (m is None or (own>>idx[b])&1): return ('seat',idx[b],name)","            if b in idx: return ('seat',idx[b],name)\n            return ('seat',idx.get(b,-1),name)","a seat resolved from what the checker holds"),
# draft 6: what the record can't say is unknown in the answer
("    return (bool(J['open']),kb(J['bare']) if J['bare'] is UNK else bool(J['bare']),","    return (bool(J['open']),False if J['bare'] is UNK else bool(J['bare']),",'an unknown bare result shown closed'),
('    code=lambda x: None if x is None else 5 if x is UNK else STATE.index(x)','    code=lambda x: None if x is None or x is UNK else STATE.index(x)','an unknown bare state shown as not binding'),
('    t=m.twin(ch); return None if t is UNKLINE else m.kv(t)','    t=m.twin(ch); return m.kv(ch) if t is UNKLINE else m.kv(t)',"the version bare on an unknown line read as the line's"),
('            if ev is UNK: return None  ',"            if ev is UNK: return ('judged',None,False,enc(m.judge(p,R,ch,None,None,False,True),I))  ",'a bare side whose landing is unknown judged where it stands'),
('    return (STATUS.index(st),None if bst is UNK else STATUS.index(bst),',"    return (STATUS.index(st),STATUS.index('unmatched') if bst is UNK else STATUS.index(bst),",'an unknown bare status shown unmatched'),
("    return (bool(ok),listed(m,g) if gr['sound'] else (),None if m.twin(ch) is UNKLINE else","    return (bool(ok),listed(m,g) if gr['sound'] else (),False if m.twin(ch) is UNKLINE else",'a standing on an unknown line shown not standing bare'),
('        pb=m.bare_permits(p,R,g); res=(bool(m.permits(p,R,g)),Jd,None if pb is UNK else bool(pb))','        pb=m.bare_permits(p,R,g); res=(bool(m.permits(p,R,g)),Jd,bool(pb is not UNK and pb))','an act unknown bare shown not permitted bare'),
# draft 7: unknown is exact
("            if t_ is UNKLINE: b=None\n","",'a bare certificate on an unknown line is empty'),
# draft 8
("    if X!='charter' and not m.on_bare_chain(v): return","    if False: return","a truth's judged decision read bare onto a block the bare chain doesn't hold"),
# draft 10
("    code=lambda x: None if x is None else 5 if x is UNK else STATE.index(x)","    code=lambda x: None if x is None else 5 if x is UNK else STATE.index('refuted' if x=='disputed' else x)","a disputed state answered as refuted"),
# draft 15: the ledger field is an id, read at step 3
# the port to version 2: a report's re-judgments at its pin carry their certificate, its maker apart (P280), caught by A742
("        if kind!='full': return super().rjudge(p,r,ch,h,j,kind)\n        return s.judge(p,r,ch,h,s.vo(s.seat_of(j)))","        return super().rjudge(p,r,ch,h,j,kind)","the pin's re-judgments with no certificate, as the port had it"),
("        return s.judge(p,r,ch,h,s.vo(s.seat_of(j)))","        return s.judge(p,r,ch,h,None)","the pin's re-judgments with nobody apart"),
("    if not is_digest(led) or kind not in NEEDS","    if not isinstance(led,str) or kind not in NEEDS","a ledger field need only be text"),
# K1 draft 2: a status needs the version before its block's first pin (A777, P350)
("    if pin is not None and pin.up is not None and m.status(R,X,bid,ch) not in ('unmatched','uncertified'): out.add(m.kv(pin.up))   # it only closes (P350)\n","","a status needs nothing of the version before its first pin"),
]
# Deleted for draft 5, argued: a judgment's bare half needing no version of its own (a version in force bare is one the
# line was under with rulings until a change of version not in force bare, judged under it, so wherever the bare half's
# version is lacking the half with rulings lacks one too; section 6).
# Deleted for draft 4, each argued: another commons' proposal judged again at the pin, or marking the block (argued: judged
# at this commons' height it has no version; wrong where the other commons has a block below that height, A314, and since
# draft 15 the verdicts and judging models' mutants); a grant that names nothing read as a value (step 6 refuses it as missing before anything is decoded); and a
# bare version a checker lacks not held (section 6: one in force only bare is always implemented once the reach admits).
# Deleted as equivalent, each argued:
# - A carried copy stored over the one the checker holds: the model has one signature per id, so the copies are equal.
# - Judging over every event rebuilt rather than the anchors' reach: only the anchors' reach is rebuilt.
# - Standing that also asks that its seat be live in the charter in force: a seat in the reach that isn't live was ended
#   or replaced by a charter block on the line, which is a cut on it. 36,044 grants in reaches of 300 worlds agreed.
# - Held naming the highest version rather than the lowest, at admission or at an answer: on one line every charter block
#   cites the one before, so after the first held block the rest are held unchecked and only one version is ever named; two
#   held roots need two lines, which a full checker refuses. After admission the only version a checker can lack is the
#   one in force at the end of the line.
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
    n=int(sys.argv[1]) if len(sys.argv)>1 else 60; alive=[]; by={}; scen=0
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); mod.__file__=__file__.replace('mutants.py','model.py'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try: sc=[k for k,v in sim.scenarios(mod) if not v]
        except Exception as x: sc=['the scenarios raised %s'%type(x).__name__]
        f={}
        if not sc:
            try: f=sim.check(mod,n,5)
            except Exception as x: f={type(x).__name__:str(x)[:60]}
        if not sc and not f: alive.append(name)
        scen+=bool(sc); by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
    for k,v in by.items(): print('%-58s %s'%(k,v))
    print(len(M),'mutants:',len(M)-len(alive),'caught,',len(M)-len(alive)-scen,'of them by random worlds alone; unnoticed:',alive)
