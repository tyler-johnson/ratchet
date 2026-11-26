"""Breaks model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import sys, types
import sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
M=[
# evidence: carry, contradiction, floors, narrowing
("return all(s.get(V,of) is not None and s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v) for of,lo,hi,v in sl)","return True","carry ignores slices"),
("s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v)","s.rr(s.get(A,of),lo,hi,'names')==s.rr(s.get(V,of),lo,hi,'names')","every slice reads names only"),
("can=lambda j,W: not s.E[j].body.get('unpinned') and s.match","can=lambda j,W: s.match","unpinned evidence carries"),
("if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return", "if e.body['slices']: return", 'anyone narrows'),
("if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return", 'if False: return', 'nobody narrows'),
("+[(Y,'',None,'full') for Y in D(d)['reads']]","","without narrowing, named commons aren't inputs"),
(" and covered(sl,x['floor'])","","floors ignored"),
("            if at is None or a>at: break\n","            if at is None: break\n","a gap in the slices covers the floor"),
("or can(j,V) and not contra(j)]","or can(j,V)]","contradiction ignored"),
(" and all(Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items())","","made on ignores other commons"),
("b['result']=='fail' and l>=1","b['result']=='fail' and l==2","a fail needs full"),
("b['result']=='pass' and l==2","b['result']=='pass' and l>=1","a closing pass counts"),
("b['kind'] not in x['kinds'] or ","","any kind counts"),
("or not inr(seat[2],*x['scope']) or s.vo(seat) in gone",'or s.vo(seat) in gone','scope of evidence ignored'),
("or not inr(seat[2],*x['scope']) or s.vo(seat) in gone","or not inr(seat[2],*x['scope'])","the author's own evidence counts"),
(" or s.ats[j][0]!=x['commons']","","evidence about another commons counts"),
("        if P and F: return 'disputed',cur\n","","disputed is refuted"),
("return ('met' if s.count(E,roots,{s.vo(s.seat_of(j)) for j in P},gone)>=x['t'] else","return ('met' if len(P)>=x['t'] else",'evidence counted by key'),
("or s.rr(s.get(V,of),lo,hi,view)!=root: return None","or False: return None","slice roots unchecked"),
# rulings
("if l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass':","if l>=1:","a closing set-aside of a fail applies"),
("if l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass':","if l==2:","a closing set-aside of a pass doesn't"),
("for r in rs} if st!=bare else set()","for r in rs} if False else set()","no marks"),
("bare,_=s.state(d,p,R,ch,V,set(),False)","bare,_=s.state(d,p,R,ch,V,set(A),False)","bare state sets aside"),
("bare,_=s.state(d,p,R,ch,V,set(),False)","bare,_=s.state(d,p,R,ch,V,set(),bool(w))","bare state waives"),
("s.E[j].body['ob']==i and s.level(j,R,ch)==2]","s.E[j].body['ob']==i and s.level(j,R,ch)>=1]","a closing waiver applies"),
("s.E[j].body['target']==p and s.E[j].body['ob']==i and","s.E[j].body['target']==p and","a waiver waives everything"),
("        if out['open']!=out['bare']:\n","        if False:\n","decisions unmarked"),
("t.kind=='evidence' or t.kind=='ruling' and t.body['say'] not in SPECIAL","t.kind in('evidence','ruling')","a set-aside of a set-aside"),
# the rule language
("return not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) or f(r[3])","return f(r[3])","changes always applies"),
("return not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) or f(r[3])","return True","changes never applies"),
('return r[1] in ch.live and s.vo(ch.live[r[1]]) in s.yes(p,R,ch,r[2])','return bool(s.yes(p,R,ch,r[2]))','by any seat'),
(" and j not in A and inside(s.seat_of(j))"," and j not in A","vetoes from anyone"),
(' and s.vo(s.seat_of(j)) not in gone and s.level(j,R,ch)>=1 for j',' and s.level(j,R,ch)>=1 for j','no veto set apart'),
(' and s.vo(s.seat_of(j)) not in gone and s.level(j,R,ch)>=1 for j',' and s.vo(s.seat_of(j)) not in gone and s.level(j,R,ch)==2 for j',"closing vetoes don't count"),
("            A=s.asides(R,ch) if ruled else {}\n","            A={}\n","vetoes can't be set aside"),
('        return y>=1 and y*r[4]>=r[3]*s.count(','        return y*r[4]>=r[3]*s.count(','share of nobody'),
("for c in (chP,ch) for x in c.live.values() if inside(x)","for c in (chP,) for x in c.live.values() if inside(x)","electorate where the proposal was made"),
("for c in (chP,ch) for x in c.live.values() if inside(x)","for c in (ch,) for x in c.live.values() if inside(x)","electorate where it is judged"),
('L=s.live(s.line(s.reach[p]))&s.live(ch); out=set()','L=s.live(ch); out=set()','newcomers vote'),
('L=s.live(s.line(s.reach[p]))&s.live(ch); out=set()','L=s.live(s.line(s.reach[p])); out=set()','ended seats vote'),
("e.body['say']==a and s.level(j,R,ch)==2 and s.vo(s.seat_of(j)) in L","e.body['say']==a and s.level(j,R,ch)>=1 and s.vo(s.seat_of(j)) in L",'closing approvals count'),
('in L: out.add(s.vo(s.seat_of(j)))','in L: out.add(e.under)','every share is a voice'),
# counting, sponsors, roots
("    for r in set(roots)-gone: add('s',('i',r),1)\n","    for r in nodes: add('s',('i',r),1)\n","every seat a root"),
("    for v in nodes: add(('i',v),('o',v),1)\n","    for v in nodes: add(('i',v),('o',v),99)\n","paths may share seats"),
("        if 'author' in fl or 'sponsors' in fl: out.add(a)\n        if 'sponsors' in fl: out|=s.admitted(a,ch)","        if 'sponsors' in fl: out|=s.admitted(a,ch)","the author isn't set apart"),
("        if 'sponsors' in fl: out|=s.admitted(a,ch)\n        if 'subjects' in fl and s.E","        if 'sponsors' in fl: out|={x for x,y in E if y==a}\n        if 'subjects' in fl and s.E",'vouchers set apart as sponsors'),
("        if 'subjects' in fl and s.E[p].body['commons']=='charter':",'        if False:','subjects not set apart'),
("        return {s.vo(x) for nm,x in c.live.items() if 'root/'+nm in c.state}",'        return {s.vo(x) for nm,x in c.live.items()}','every live seat a root'),
("    if any(n.startswith('root/') and 'seat/'+n[5:] not in new for n in new): return False",'    pass','a root/ entry outlives its seat'),
("for a in counted(c.up.state['rule/charter'][1])])","for a in ('approve','veto')])","every ruling sponsors"),
('                else: c.sponsors[new]=frozenset(Y)','                else: pass','nobody sponsors'),
("if s.E[j].kind=='vouch' and s.level(j,R,ch)==2}","if s.E[j].kind=='vouch' and s.level(j,R,ch)>=1}","closing vouches count"),
("            E|={(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(R) if s.E[j].kind=='vouch' and s.level(j,R,ch)==2}\n",'','vouches ignored'),
# adoption
("if 'sealed' not in c.state and not s.could_open(c,r): return None","pass","lockouts adopted"),
("        if op=='changes': return not inr(nm,r[1],r[2]) or f(r[3])\n        if op=='none'","        if op=='changes': return True\n        if op=='none'","adoption ignores changes"),
("        if op=='changes': return not inr(nm,r[1],r[2]) or f(r[3])\n        if op=='none'","        if op=='changes': return f(r[3])\n        if op=='none'","adoption needs every change possible"),
("return y>=r[3] if op=='count' else y>=1","return y>=r[3] if op=='count' else True","adoption: share of nobody"),
# obligations
('span=path[path.index(chP):]','span=path[-1:]','charter obligations only as judged'),
('span=path[path.index(chP):]','span=[chP]','charter obligations only where proposed'),
("e.kind=='obligation' and s.level(j,R,ch)>=1","e.kind=='obligation' and s.level(j,R,ch)==2","added obligations need full"),
("else e.body['target'] is None and stand(e.body['def'])","else e.body['target'] is None",'standing obligations everywhere'),
("stand=lambda d: touch(d) and any('lifted/'+oid(d) not in c.state for c in span)",'stand=touch','nothing is lifted'),
("if D(d)['standing'] and stand(d): out[oid(d)]=d","pass","landed standing obligations ignored"),
("if D(d)['standing'] and stand(d): out","if stand(d): out","everything landed stands"),
("for d in b.get('obliges',()): out[oid(d)]=d","pass","a proposal's own obligations ignored"),
("touch=lambda d: D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)","touch=lambda d: D(d)['commons']==X","an obligation's region ignored"),
# versions, decisions, kinds
("        elif below is not None: M=s.manifest(s.chain(R,X,ch)[0][below-1])\n","","landings judged on their own base"),
("            if Y!=X: cur[Y]=s.manifest(s.chain(R,Y,ch)[0][-1])\n","            pass\n","other commons not current"),
("or s.level(p,R,ch)!=2 or s.done(p,X,R,ch,below)","or s.done(p,X,R,ch,below)","dead proposals open"),
("or s.level(p,R,ch)!=2 or s.done(p,X,R,ch,below)","or s.level(p,R,ch)!=2","carried out twice"),
("for h,bid in enumerate(s.chain(R,X,ch)[0][1:below],1):","for h,bid in enumerate(s.chain(R,X,ch)[0][1:],1):","standing obligations from blocks above a landing"),
("and need(e) in g['acts']","","anything covered"),
("return s.within(w) and need(e) in s.grants[s.E[w].under]['acts']","return s.within(w)","powerless keys cite"),
('if frm is not None and name[5:] in c.up.live: s.voices[new]=s.vo(c.up.live[name[5:]])','if False: pass','a rotation is a new voice'),
('if frm is not None and name[5:] in c.up.live: s.voices[new]=s.vo(c.up.live[name[5:]])     # a rotation continues the voice\n                else: c.sponsors[new]=frozenset(Y)','if frm is not None and name[5:] in c.up.live: s.voices[new]=s.vo(c.up.live[name[5:]])\n                c.sponsors[s.vo(new)]=frozenset(Y)',"a rotation's approvers sponsor"),
("        if 'subjects' in fl and s.E[p].body['commons']=='charter':","        if 'subjects' in fl:",'names on any commons make subjects'),
("if not ob_ok(b['def']) or D(b['def'])['commons']=='charter': return False","if not ob_ok(b['def']): return False",'a key may oblige the charter'),
("        if X!='charter':                                                     # the charter",'        if True:                                                     # the charter',"keys' obligations bind the charter"),
("(touch(e.body['def']) if e.body['target']==p else","(True if e.body['target']==p else",'an obligation event binds outside its region'),
("e.body['target'] is None and stand(e.body['def'])): out","e.body['target'] is None and touch(e.body['def'])): out","a lifting frees keys' standing obligations from nothing"),
("stand=lambda d: touch(d) and any('lifted/'+oid(d) not in c.state for c in span)","stand=lambda d: touch(d) and 'lifted/'+oid(d) not in chP.state",'lifted only where proposed'),
("return s.E[b['target']].kind=='proposal' and not D(b['def'])['standing'] if","return s.E[b['target']].kind=='proposal' if",'a named obligation may stand'),
("and s.vo(seat) in s.live(ch) or b['result']=='fail'","or b['result']=='fail'","an ended seat's pass counts"),
('s.count(E,roots|frozenset(s.roots(chP)),El,gone)','s.count(E,roots,El,gone)',"the electorate counts only from today's roots"),
("if s.manifest(x) is not None and root_of(s.manifest(x))==b['base']),None)",'),None)','a proposal judged on the head'),
('        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp})\n',"        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp}|{(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(r) if s.E[j].kind=='vouch' and s.level(j,r,c.up)==2})\n",'adoption counts vouches'),
("    if any(n.startswith('oblige/') and not set(D(v[1])['reads'])","    if False and any(n.startswith('oblige/') and not set(D(v[1])['reads'])","an obligation may read what doesn't exist"),
("and all(len(f)==4 and (f[0] is None or f[0] in x['reads']) and",'and all(len(f)==4 and',"a floor on what isn't read"),
("E|={(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(R)","E|={(s.seat_of(j),s.E[j].body['seat']) for j in bits(R)",'vouches by seat, not voice'),
('y=s.count(E,roots,{s.vo(x) for x in live if within(x,r[2]) and makes(x,r[1])},gone(r[-1]))', 'y=len({x for x in live if within(x,r[2]) and makes(x,r[1])}-gone(r[-1]))', 'adoption counts seats plainly'),
('can(j,s.ats[k]) or can(k,s.ats[j])) for k in ev)   # only','can(k,s.ats[j])) for k in ev)   # only','contradiction one way only'),
("contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and",'contra=lambda j: any(res(k)!=res(j) and','a pass silences a fail'),
("contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and","contra=lambda j: res(j)=='pass' and any(",'agreement contradicts'),
('cur=[j for j in ev if s.made(j,V) or can(j,V) and not contra(j)]','cur=[j for j in ev if (s.made(j,V) or can(j,V)) and not contra(j)]',"contradicted evidence doesn't count where it was made"),
('b=sorted(ends); names=[x for x in (free(lo,hi) for lo,hi in zip(b,b[1:]+[None])) if x is not None]','b=sorted(ends); names=b','adoption tries names it would refuse'),
("makes=lambda x,act: has(x,'rule') and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap in no.get(act,()))", "makes=lambda x,act: has(x,'rule')", 'adoption ignores none on what it counts'),
('inside=lambda x: s.vo(x) in subj if subj is not None else inr(x[2],*r[2])','inside=lambda x: True if subj is not None else inr(x[2],*r[2])','subjects as a seat set means everyone'),
('            at=s.landed(p,R,ch)\n','            at=None\n','landed states drift'),
('if a<=x<b: x=b','if False: x=b','every name is free'),
("in s.grants[e.under]['acts'] and e.body['slices']: return","in s.grants[e.under]['acts']: return",'narrowed with no slices carries everywhere'),
('return nones(r[3],nm) if inr(nm,r[1],r[2]) else {}','return nones(r[3],nm)','a none binds outside its region'),
('and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap','and not any(within(x,sc) for sc,ap',"a none's apart ignored in the best case"),
('and s.count(E,roots,waivers)<2: return False','and s.count(E,roots,waivers)<1: return False','one voice may clear the charter'),
('return any(s.count(*s.graph(X,c),{v},gone)>=1','return any(s.count(*s.graph(X,c),{v})>=1','heard ignores apart'),
('and (ob_ is None or s.defined(ob_,s.reach[w]))','','citers need not know the obligation'),
("s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and",'s.fit=shape(s.gen,{}) and','a genesis may hold ended/'),
("b['result']=='fail' and l>=1 and s.heard(j,R,ch,gone)): return False","b['result']=='fail' and l>=1): return False",'a voice that counts for nothing refutes'),
("s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and ('sealed' in s.gen or s.could_open(s.root,0))",'s.fit=True','genesis unchecked'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','','heard only where judged'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','        if first is not None: at.append((first.reach,first))\n','heard with the reaching block in force'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','        at.append((s.reach[j],s.line(s.reach[j])))\n','heard where its signer made it'),
('return any(s.count(*s.graph(X,c),{v},gone)>=1 for X,c in at)','return any(s.count(*s.graph(X,c),{v})>=1 for X,c in at)','heard ignores apart'),
('first=next((c for c in s.path(ch)[1:] if (c.reach>>j)&1),None)','first=next((c for c in s.path(ch)[::-1][:-1] if (c.reach>>j)&1),None)','heard under the last block that reached it'),
("and ('sealed' in s.gen or s.could_open(s.root,0))",'and s.could_open(s.root,0)','a sealed genesis is checked'),
('if js: r=s.reach[js[0]]&~(1<<js[0]); return (p,r,s.line(r),h)','if js: r=s.reach[js[-1]]&~(1<<js[-1]); return (p,r,s.line(r),h)','landed by the last first report'),
("if s.E[c.at].body['proposal']==p: return (p,c.reach&~(1<<c.at),c.up,None)","if s.E[c.at].body['proposal']==p: return (p,c.reach,c,None)","a charter block's judgment includes itself"),
]
if __name__=='__main__':
    import os
    if os.environ.get('PYTHONHASHSEED')!='0': os.execve(sys.executable,[sys.executable]+sys.argv,dict(os.environ,PYTHONHASHSEED='0'))
    n=int(sys.argv[1]) if len(sys.argv)>1 else 200; alive=[]; by={}
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); mod.__file__=__file__.replace('mutants.py','model.py'); exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        try:
            sc=[k for k,v in sim.scenarios(mod.Model) if not v]
            f=sim.check(mod.Model,n,5) if not sc else {}
        except Exception as x: sc=[]; f={type(x).__name__:str(x)[:60]}
        if not sc and not f: alive.append(name)
        by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
    for k,v in by.items(): print('%-50s %s'%(k,v))
    print(len(M),'mutants:',len(M)-len(alive),'caught; unnoticed:',alive)
