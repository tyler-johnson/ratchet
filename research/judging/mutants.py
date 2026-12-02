"""Breaks model.py one rule at a time. The scenarios or the checks in sim.py must notice."""
import sys, types
import sim
SRC=open(__file__.replace('mutants.py','model.py')).read()
BSRC=open(__file__.replace('judging','blocks').replace('mutants.py','model.py')).read()
LOADB="exec(compile(open(_p).read(),_p,'exec'),B.__dict__)"
def bm(a,b,name):
    """A mutant of the blocks model's code, as this model loads it."""
    assert BSRC.count(a)==1,(BSRC.count(a),name)
    return (LOADB,"exec(compile(open(_p).read().replace(%r,%r),_p,'exec'),B.__dict__)"%(a,b),name)
M=[
# a share's obligations (version 3, P281 to P289)
("        for d in s.chain_obliges(p):","        for d in ():","a share's list binds nothing"),
("['path'][1:] for d in s.E[q].body.get('obliges',())","['path'][2:] for d in s.E[q].body.get('obliges',())","a share below sheds its parent's list"),
("            if touch(d): out[oid(d)]=d\n        if X!='charter':","            out[oid(d)]=d\n        if X!='charter':","a share's list binds whatever its region"),
("        for d in s.chain_obliges(p):","        for d in (s.chain_obliges(p) if below is None else ()):","a share's list binds only where the proposal stands"),
("all(ob_ok(d) and not D(d)['standing'] for d in b['obliges'])","all(ob_ok(d) for d in b['obliges'])","a share lists a standing obligation"),
("bool(b['obliges']) and max(s.kernels)>=3 and ","bool(b['obliges']) and ","a share lists obligations on a ledger that can't name 3"),
("s.E[j].kind in('proposal','share') and any(oid(d)==i","s.E[j].kind=='proposal' and any(oid(d)==i","a share's list defines nothing a citer may name"),
# evidence: carry, contradiction, floors, narrowing
("return A is not None and all(s.get(V,of) is not None and s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v) for of,lo,hi,v in sl)","return True","carry ignores slices"),
("s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v)","s.rr(s.get(A,of),lo,hi,'names')==s.rr(s.get(V,of),lo,hi,'names')","every slice reads names only"),
("can=lambda j,W: not s.E[j].body.get('unpinned') and s.match","can=lambda j,W: s.match","unpinned evidence carries"),
("if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return", "if e.body['slices']: return", 'anyone narrows'),
("if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return", 'if False: return', 'nobody narrows'),
("+[(Y,'',None,'full') for Y in D(d)['reads']]","","without narrowing, named commons aren't inputs"),
(" and covered(sl,x['floor'])","","floors ignored"),
("            if at is None or a>at: break\n","            if at is None: break\n","a gap in the slices covers the floor"),
("or can(j,V) and not contra(j)]","or can(j,V)]","contradiction ignored"),
(" and all(Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items())","","made on ignores other commons"),
("fl=lambda: l>=1 and","fl=lambda: l==2 and","a fail needs full"),
("ps=lambda: l==2 and","ps=lambda: l>=1 and","a closing pass counts"),
("b['kind'] not in x['kinds'] or ","","any kind counts"),
("or not inr(seat[2],*x['scope']) or s.vo(seat) in gone",'or s.vo(seat) in gone','scope of evidence ignored'),
("or not inr(seat[2],*x['scope']) or s.vo(seat) in gone","or not inr(seat[2],*x['scope'])","the author's own evidence counts"),
(" or A[0]!=x['commons']","","evidence about another commons counts"),
("            if P and F: return 'disputed'\n","","disputed is refuted"),
("return 'met' if s.count(E,roots,{s.vo(s.seat_of(j)) for j in P},gone)>=x['t'] else","return 'met' if len(P)>=x['t'] else",'evidence counted by key'),
("or s.rr(s.get(V,of),lo,hi,view)!=root: return None","or False: return None","slice roots unchecked"),
# rulings
("if (l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass') and j not in s.muted:","if l>=1 and j not in s.muted:","a closing set-aside of a fail applies"),
("if (l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass') and j not in s.muted:","if l==2 and j not in s.muted:","a closing set-aside of a pass doesn't"),
("                if a is not None and a[0]!=a[1]: mk|=Jr['own'][i]","                if False: mk|=Jr['own'][i]","no marks"),
("        if s.BARE or s.inert: return {}\n        key=('aside',R,ch.at)","        if s.inert: return {}\n        key=('aside',R,ch.at)","bare state sets aside"),
("            w=[] if quiet else s.waivers(p,i,R,ch)","            w=[] if s.inert else s.waivers(p,i,R,ch)","bare state waives"),
("s.E[j].body['ob']==i and s.level(j,R,ch)==2 and j not in s.muted]","s.E[j].body['ob']==i and s.level(j,R,ch)>=1 and j not in s.muted]","a closing waiver applies"),
("s.E[j].body['target']==p and s.E[j].body['ob']==i and","s.E[j].body['target']==p and","a waiver waives everything"),
("        if out['open']!=out['bare']:\n","        if False:\n","decisions unmarked"),
("t.kind=='evidence' or t.kind=='ruling' and t.body['say'] not in SPECIAL","t.kind in('evidence','ruling')","a set-aside of a set-aside"),
# the rule language
("return True if not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) else f(r[3])",'return f(r[3])','changes always applies'),
("return True if not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) else f(r[3])",'return True','changes never applies'),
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
("            M=s.manifest(c[below-1]) if len(c)>=below else None\n","            M=None\n","landings judged on their own base"),
("            if Y!=X: cur[Y]=s.manifest(s.chain(R,Y,ch)[0][-1])\n","            pass\n","other commons not current"),
("if rules is None or s.level(p,R,ch)!=2: s.memo[key]=out; return out","if rules is None: s.memo[key]=out; return out","dead proposals open"),
("        out['done']=s.done(p,X,R,ch,below); out['on']","        out['done']=False; out['on']","carried out twice"),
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
("ps=lambda: l==2 and s.vo(seat) in s.live(ch);","ps=lambda: l==2;","an ended seat's pass counts"),
('s.count(E,roots|frozenset(s.roots(chP)),El,gone)','s.count(E,roots,El,gone)',"the electorate counts only from today's roots"),
("if s.manifest(x) is not None and root_of(s.manifest(x))==b['base']),None)",'),None)','a proposal judged on the head'),
('        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp})\n',"        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp}|{(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(r) if s.E[j].kind=='vouch' and s.level(j,r,c.up)==2})\n",'adoption counts vouches'),
("    if any(n.startswith('oblige/') and not set(D(v[1])['reads'])","    if False and any(n.startswith('oblige/') and not set(D(v[1])['reads'])","an obligation may read what doesn't exist"),
("and all(len(f)==4 and (f[0] is None or f[0] in x['reads']) and",'and all(len(f)==4 and',"a floor on what isn't read"),
("E|={(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(R)","E|={(s.seat_of(j),s.E[j].body['seat']) for j in bits(R)",'vouches by seat, not voice'),
('y=s.count(E,roots,{s.vo(x) for x in live if within(x,r[2]) and makes(x,r[1])},gone(r[-1]))', 'y=len({x for x in live if within(x,r[2]) and makes(x,r[1])}-gone(r[-1]))', 'adoption counts seats plainly'),
('can(j,s.at(k)) or can(k,s.at(j))) for k in ev)   # only','can(k,s.at(j))) for k in ev)   # only','contradiction one way only'),
("contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and",'contra=lambda j: any(res(k)!=res(j) and','a pass silences a fail'),
("contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and","contra=lambda j: res(j)=='pass' and any(",'agreement contradicts'),
('cur=[j for j in ev if s.made(j,V) or can(j,V) and not contra(j)]','cur=[j for j in ev if (s.made(j,V) or can(j,V)) and not contra(j)]',"contradicted evidence doesn't count where it was made"),
('b=sorted(ends); names=[x for x in (free(lo,hi) for lo,hi in zip(b,b[1:]+[None])) if x is not None]','b=sorted(ends); names=b','adoption tries names it would refuse'),
("makes=lambda x,act: has(x,'rule') and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap in no.get(act,()))", "makes=lambda x,act: has(x,'rule')", 'adoption ignores none on what it counts'),
('inside=lambda x: s.vo(x) in subj if subj is not None else inr(x[2],*r[2])','inside=lambda x: True if subj is not None else inr(x[2],*r[2])','subjects as a seat set means everyone'),
("        if below is None and not here: Lr=s.landed_at(p,R,ch); Lb=s.bare_landed(p,R,ch) if kind=='full' else s.half_call(s.landed_at,p,R,ch)","        if False: Lr=s.landed_at(p,R,ch); Lb=s.bare_landed(p,R,ch) if kind=='full' else s.half_call(s.landed_at,p,R,ch)",'landed states drift'),
('if a<=x<b: x=b','if False: x=b','every name is free'),
("in s.grants[e.under]['acts'] and e.body['slices']: return","in s.grants[e.under]['acts']: return",'narrowed with no slices carries everywhere'),
('return nones(r[3],nm) if inr(nm,r[1],r[2]) else {}','return nones(r[3],nm)','a none binds outside its region'),
('and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap','and not any(within(x,sc) for sc,ap',"a none's apart ignored in the best case"),
('and s.count(E,roots,waivers)<2: return False','and s.count(E,roots,waivers)<1: return False','one voice may clear the charter'),
('return any(s.count(*s.graph(X,c),{v},gone)>=1','return any(s.count(*s.graph(X,c),{v})>=1','heard ignores apart'),
('and (ob_ is None or s.defined(ob_,s.reach[w]))','','citers need not know the obligation'),
("s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and",'s.fit=shape(s.gen,{}) and','a genesis may hold ended/'),
("fl=lambda: l>=1 and s.heard(j,R,ch,gone)","fl=lambda: l>=1",'a voice that counts for nothing refutes'),
("s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and ('sealed' in s.gen or s.could_open(s.root,0))",'s.fit=True','genesis unchecked'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','','heard only where judged'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','        if first is not None: at.append((first.reach,first))\n','heard with the reaching block in force'),
('        if first is not None: at.append((first.reach&~(1<<first.at),first.up))\n','        at.append((s.reach[j],s.line(s.reach[j])))\n','heard where its signer made it'),
('return any(s.count(*s.graph(X,c),{v},gone)>=1 for X,c in at)','return any(s.count(*s.graph(X,c),{v})>=1 for X,c in at)','heard ignores apart'),
('first=next((c for c in s.path(ch)[1:] if (c.reach>>j)&1),None)','first=next((c for c in s.path(ch)[::-1][:-1] if (c.reach>>j)&1),None)','heard under the last block that reached it'),
("and ('sealed' in s.gen or s.could_open(s.root,0))",'and s.could_open(s.root,0)','a sealed genesis is checked'),
("    def lowest(s,js): return js[0]","    def lowest(s,js): return js[-1]","landed by the last first report"),
("        r=s.reach[ev]&~(1<<ev); return (p,r,s.line(r),","        r=s.reach[ev]; return (p,r,s.line(r),","a charter block's judgment includes itself"),
# draft 7: bare, the blocks below are read bare too
('            x=st(R,X,bid,ch)\n',"            x=s.ruled_call(s.status,R,X,bid,getattr(ch,'real',ch))\n",'bare, standing obligations from the ruled statuses below'),
('        return OR(AND([ISM(st(R,X,b,ch)),',"        return OR(AND([ISM(s.ruled_call(s.status,R,X,b,getattr(ch,'real',ch))),",'bare, carried out by the ruled statuses below'),
("                if a is None or b is None: mk|=s.brought(i,p,R,ch,below,kind)","                if False: mk|=s.brought(i,p,R,ch,below,kind)","an obligation that binds one way only is unmarked"),
("st=a[0] if a else None; bare=b[0] if b else None; mk=set()","st=a[0] if a else b[0]; bare=b[0] if b else a[0]; mk=set()","an obligation that binds one way binds both"),
("open=Jr['open'] if Lr is None else False,bare=Jb['bare'] if Lb is None or Lb is UNK else False","open=Jr['open'] if Lr is None else False,bare=False",'a landing is closed bare, however it landed'),
("        try: v=s.bare_call(s.world_block,n)","        try: v=s._rvalid.get(n)","bare, a report is matched as it was with rulings"),
("            if Jr['done']!=Jb['done']: out['mark']|=s.differing(R,s.E[p].body['commons'],ch,below,lambda h,bid: s.body[bid]['change']==s.E[p].body['change'],kind)","            if Jr['done']!=Jb['done']: out['mark']|=s.differing(R,s.E[p].body['commons'],ch,below,lambda h,bid: True,kind)","carried out one way only, marked by every block below"),
# draft 8: bare through the charter, one-way obligations' own rulings, bare landings, rulings below that cancel
('        if up is c.up:                                                               # the line so far as it is: in force iff open bare\n','        if up is c.up: return c\n        if False:\n','bare, every charter block is in force'),
('        if o is not UNK and not o: return None\n','        o=True\n',"bare, a charter block's decision isn't judged again"),
("        return s.BARE and not s.HALF and not s.made_bare(g)","        return False","bare, a seat set only through a ruling keeps its grant"),
("            if name.startswith('seat/') and name[5:] in t.live: t.ends[t.live.pop(name[5:])]=None","            if False: t.ends[t.live.pop(name[5:])]=None","bare, a seat a block in force bare removes stays live"),
("Lb=s.bare_landed(p,R,ch) if kind=='full' else s.half_call(s.landed_at,p,R,ch)   #",'Lb=Lr   #','the bare landing is the landing with rulings'),
("                mk|=lm                                                                    # the charter line differs bare","                pass","a state the charter line changes is unmarked"),
("|Jr['on']|out['ownall']|lm|s.read_marks(p,R,ch,below,kind)","|Jr['on']|out['ownall']|lm","rulings below that cancel go unnamed"),
("                if a is not None and a[0]!=a[1]: mk|=Jr['own'][i]","                if a is not None and b is not None and a[0]!=a[1]: mk|=Jr['own'][i]","a one-way obligation's own rulings go unnamed"),
("        if kind=='full' and not same: out=s.overlay(out,s.jd(p,R,ch,below,here,x,'half'))","        pass","marks found only against the bare line"),
('                if p is not None and s.inforce(c) is not True: out|=','                if False: out|=','the charter line has no marks'),
# draft 9: bare reads what each event names on the bare line, and the rules the round settled
('        o=s.block_open(n,r,up)  ','        o=s.ruled_call(s.half_call,s.block_open,n,r,c.up)  ',"bare, a charter block's decision judged on the line as it is"),
("        if not e.covered or s.phantom(path[0]) or","        if not e.covered or s.level(n,s.reach[n],up)!=2 or s.phantom(path[0]) or","bare, a charter block's maker must be full"),
("        if out['open']!=out['bare']:\n            out['mark']=set().union(","        if True:\n            out['mark']=set().union(","rulings that cancel mark a decision the same both ways"),
("        binds=lambda d: D(d)['standing'] and D(d)['commons']==X","        binds=lambda d: D(d)['commons']==X","a marked decision reads blocks below by the obligations both list"),
("        t.pins={X:v for X,v in c.pins.items() if 'commons/'+X in t.state}","        t.pins=c.pins","bare, a commons only a ruling added keeps its chain"),
("        return s.differing(R,X,ch,None,lambda h,bid: s.body[bid]['change']==s.E[p].body['change'],kind)|lm","        return s.differing(R,X,ch,None,lambda h,bid: s.body[bid]['change']==s.E[p].body['change'],kind)","a landing on another commons leaves out the line's marks"),
# draft 10: what read what a charter ruling changed is unknown bare, and unknown is combined by Kleene's rules
("        if not s.BARE or s.HALF: return False\n        key=('unk',j)","        return False\n        key=('unk',j)",'bare, evidence that read what a ruling changed is known, read as it was made'),
("        if not s.BARE or s.HALF: return False\n        key=('unk',j)","        return False\n        key=('unk',j)\n    def at(s,j):\n        if not s.BARE or s.HALF: return s.ats[j]\n        return s.derive_at(j,lambda k,X: (s.gen if k==G else s.twin(s.blocks[k]).state if k in s.blocks else None) if X=='charter' else s.mani(k,X))\n    def _p110(s):\n        key=None",'bare, evidence re-read on the bare line, as draft 9 read it'),
("        out=any(not s.block_bare(j,Y,k) for Y,k in named.items() if Y!='charter')",'        out=False',"bare, evidence on a block that bare isn't one is known"),
("        if view=='names': return set(A)^set(Bm)\n",'',"bare, a names slice is unknown wherever an entry's content differs"),
("        if U:                                                                            # bare","        if False:                                                                        # bare",'bare, unknown evidence on an obligation leaves its state known'),
('            return UNKLINE if ok else None  ','            return t if ok else None  ','bare, a re-read charter block whose decision is unknown is in force'),
("else UNK if v[0 if ruled else 1] is UNK else","else True if v[0 if ruled else 1] is UNK else",'bare, an unknown state counts as met'),
("        if op=='any': return OR(map(f,r[1:]))","        if op=='any': x=list(map(f,r[1:])); return UNK if any(y is UNK for y in x) else OR(x)",'bare, any is unknown wherever a term is'),
('        elif not x: return False\n    return UNK if u else True','        elif not x: return UNK if u else False\n    return UNK if u else True','bare, all is unknown where an earlier term is, though a later one is false'),
('                if p is not None and s.inforce(c) is not True: out|=','                if p is not None and s.inforce(c) is False: out|=',"the line's marks leave out a block unknown in force bare"),
('            if i in U: st=bare=UNK;','            if False: st=bare=UNK;','bare, an obligation from a block below whose bare status is unknown binds'),
('            if i in U: st=bare=UNK;','            if i in U: continue;',"bare, an obligation from a block below whose bare status is unknown doesn't bind"),
("            if st=='matched' or st is UNK:\n","            if st=='matched':\n",'bare, a landing passes over a block below whose bare status is unknown'),
("def ISM(st): return UNK if st is UNK else st=='matched'","def ISM(st): return st=='matched'",'bare, carried out passes over a block whose bare status is unknown'),
("        if a is UNK: return UNK\n","        if a is UNK: return 'unmatched'\n",'bare, a block with a report whose match is unknown is unmatched'),
# draft 11: unknown is exact; evidence known bare is read on the bare line; half mode never reads it
("        if s.BARE and not s.HALF: return s.bare_at(j)\n        return s.ats[j]","        return s.ats[j]",'bare, evidence known bare keeps the version it was made on'),
("        return t is not UNKLINE and ('commons/'+Y in t.state or 'commons/'+Y not in c.state)","        return True",'bare, a commons only a ruling added has a genesis'),
("        if not out and s.bare_at(j) is None: out=True","        if False: out=True","bare, evidence whose change doesn't apply there is known"),
("        dt=s.doubt(u); A=s.ats[u]; sl=s.eff(u,d); F=s.fixed(u,dt)\n        if A[0]==V[0]","        return True\n        if A[0]==V[0]",'bare, unknown evidence bears wherever it would count'),
("        b=s.E[j].body; p=b['p']; X=s.E[p].body['commons'] if p is not None else b.get('commons'); out={'charter'}","        b=s.E[j].body; p=b['p']; X=s.E[p].body['commons'] if p is not None else b.get('commons'); out=set()","bare, unknown evidence read the charter as it was made"),
("return (UNKNM if F else UNK),cur","return UNK,cur",'bare, unknown evidence beside a known current fail leaves met unknown'),
("        elif either: ok=b['result'] in('pass','fail') and (ps() or fl())\n","        elif either: ok=b['result']=='pass' and ps() or b['result']=='fail' and fl()\n",'bare, unknown evidence counts only as it said'),
("        if not s.HALF and s.ruled_call(s.line","        if s.ruled_call(s.line",'half mode reads the bare line'),
("t.pins=c.pins; t.reach=c.reach","t.pins=c.pins; t.reach=0","bare, a charter block read as a checkpoint reaches nothing"),
('        t=s.twin(ch); return UNK if t is UNKLINE else s.bare_call(s.level,i,R,t)','        t=s.twin(ch); return s.half_call(s.level,i,R,ch) if t is UNKLINE else s.bare_call(s.level,i,R,t)','bare, a level on an unknown line is read on the line as it is'),
# draft 12: unknown evidence that only contradicts, and which blocks are one bare
("or quiet and known([j for j in P if j not in quiet])!=known(P):","or bool(quiet):",'bare, unknown evidence bears wherever it could silence a pass'),
("            quiet=set().union(set(),*[s.silences(u,d,carried) for u in U if s.countable(u,d,R,ch,gone,'fail')])\n","            quiet=next((q for q in [s.silences(u,d,carried) for u in U if s.countable(u,d,R,ch,gone,'fail')] if known([j for j in P if j not in q])!=known(P)),set())\n",'bare, each fail that could silence a pass is weighed alone'),
("for u in U if s.countable(u,d,R,ch,gone,'fail')])","for u in U if s.countable(u,d,R,ch,gone,'either')])",'bare, unknown evidence silences as a pass too'),
("                s.memo[key]=on or any(","                s.memo[key]=k in s.valid or False and any(",'bare, a block of another commons is one only by the event named'),
("                s.memo[key]=on or any(","                s.memo[key]=on or False and any(",'bare, a block off the bare chain with a report valid bare is no block'),
("                on=t is not None and t is not UNKLINE and bid in s.chain(R,Y,t)[0]","                on=False",'bare, a block the bare line pins with no report valid bare is no block'),
("        if X in out: out.add(None)\n        return out","        if X in out and X!='charter': out.add(None)\n        return out","bare, a charter proposal's proposed version is read as made"),
# draft 13: an obligation's own rulings on the bare line, what a proposed version in doubt holds, and own reach
("                if b is not None and i in Jb.get('bown',{}): mk|=Jb['bown'][i]","                pass","an obligation's own rulings named only where they change it with the line as it is"),
("                if ob_:\n","                if False:\n","bare, an obligation's own rulings never put back"),
("        return {n:to for n,_,to in s.E[p].body['change']} if None in dt and p is not None else {}","        return {}","bare, a proposed version in doubt matches anything"),
("{k for k in carried if s.carry(u,sl,A,s.at(k),dt,(),F) or s.carry(k,s.eff(k,d),s.at(k),A,(),dt,{},F)}","{k for k in carried if s.carry(u,sl,A,s.at(k),dt,()) or s.carry(k,s.eff(k,d),s.at(k),A,(),dt)}","bare, what a proposed version in doubt holds is ignored when silencing"),
("        return s.carry(u,sl,A,V,dt,(),F)","        return s.carry(u,sl,A,V,dt,())","bare, what a proposed version in doubt holds is ignored when carrying"),
("(fits(V[1],F) if None in dt else root_of(A[1])==root_of(V[1]))","(None in dt or root_of(A[1])==root_of(V[1]))","bare, what a proposed version in doubt holds is ignored when made on"),
("and B.block_id(s.E[i].body)==bid and i in s.valid for i in bits(R))","and B.block_id(s.E[i].body)==bid and i in s.valid for i in range(len(s.E)))","bare, a block is one by a report outside the evidence's own reach"),
# draft 14: every own ruling put back, as it applies with rulings, and where binding is unsure; the charter in doubt kept
("            if s.BARE and not s.HALF and not s.inert:                               # on the bare line","            if s.BARE and not s.HALF and not s.inert and i not in U:                # on the bare line","bare, an obligation's own rulings put back only where it surely binds"),
("                    if (UNK if sb is UNKNM else sb)!=binds: out['bown'][i]=ob_","                    if (UNK if sb is UNKNM else sb)!=bare: out['bown'][i]=ob_","bare, put-back compared with the state unknown for being unsure"),
("        rc=getattr(ch,'real',ch); A=s.ruled_call(s.asides,R,rc); w=s.ruled_call(s.waivers,p,i,R,rc)","        rc=getattr(ch,'real',ch); A={t:[j for j in rs if s.level(j,R,ch)==2] for t,rs in s.ruled_call(s.asides,R,rc).items()}; A={t:rs for t,rs in A.items() if rs}; w=s.waivers(p,i,R,ch)","bare, an obligation's own rulings put back as they apply bare"),
("    if of is not None: return True\n","    if of is not None: return False\n","bare, a commons in doubt matches nothing"),
("(M.get(n)==t if view=='full' else (n in M)==(t is not None))","(M.get(n)==t if view=='full' else True)","bare, a names slice ignores what a proposed version in doubt fixes"),
("        U=[j for j in cand if s.unknown_ev(j,d)]","        U=[j for j in bits(R) if s.E[j].kind=='evidence' and s.E[j].body['ob']==i and s.unknown_ev(j,d)]","bare, evidence put back set aside still makes a state unknown"),
("        dt=s.doubt(u); A=s.ats[u]; sl=s.eff(u,d); F=s.fixed(u,dt)\n        if A[0]==V[0]","        dt=s.doubt(u); A=s.ats[u]; sl=s.eff(u,d); F=s.fixed(u,dt)\n        if s.bare_at(u) is not None: A=s.bare_at(u); dt=dt-{'charter',None}; F={}\n        if A[0]==V[0]","bare, unknown evidence bears from the version its at names on the bare line"),
# draft 15: the port's survivors, and rulings that cancel in what a differing decision reads. The waiver-first order was
# deleted for draft 14 as equivalent, wrongly: an obligation that binds bare only has no state with rulings to compare,
# so only the put-back names its own waiver, and weighed after the unknowns it changes nothing (A283)
("        if waived: return 'waived',cur                                                   # whatever the evidence, unknown or not\n        if U:                                                                            # bare: what it rests on can't be said\n            carried=[j for j in P if not s.made(j,V)]                                    # current only by carrying: a fail can silence them\n            quiet=set().union(set(),*[s.silences(u,d,carried) for u in U if s.countable(u,d,R,ch,gone,'fail')])\n            if any(s.bears(u,d,V) for u in U if s.countable(u,d,R,ch,gone,'either')) or quiet and known([j for j in P if j not in quiet])!=known(P): return (UNKNM if F else UNK),cur\n        return known(P),cur","        if U:                                                                            # bare: what it rests on can't be said\n            carried=[j for j in P if not s.made(j,V)]                                    # current only by carrying: a fail can silence them\n            quiet=set().union(set(),*[s.silences(u,d,carried) for u in U if s.countable(u,d,R,ch,gone,'fail')])\n            if any(s.bears(u,d,V) for u in U if s.countable(u,d,R,ch,gone,'either')) or quiet and known([j for j in P if j not in quiet])!=known(P): return (UNKNM if F else UNK),cur\n        return ('waived' if waived else known(P)),cur","bare, a waiver put back after the unknown evidence is weighed"),
("                    if (UNK if sb is UNKNM else sb)!=binds: out['bown'][i]=ob_","                    if sb!=binds: out['bown'][i]=ob_","bare, put back, unknown and known not met differ from unknown"),
("            if s.BARE and not s.HALF and not s.inert:                               # on the bare line","            if s.BARE and not s.HALF and not s.inert and hasattr(ch,'real'):       # on the bare line","bare, an obligation's own rulings put back only where the line differs bare"),
("|lm|s.read_marks(p,R,ch,below,kind)|(s.line_cl(ch) if kind=='full' else set())","|lm|s.read_marks(p,R,ch,below,kind)","a decision names no own ruling of a charter block in force bare"),
("|s.read_marks(p,R,ch,None,kind)|(s.line_cl(ch) if kind=='full' else set())|s.closure(Jr)","|s.read_marks(p,R,ch,None,kind)|s.closure(Jr)","a landed decision names no own ruling of a charter block in force bare"),
# draft 16: every own ruling of every state of a differing decision, and of what it reads below (P145); no version at a
# landing on a commons the bare charter lacks (P147)
("|Jr['on']|out['ownall']|lm|","|Jr['on']|lm|","a differing decision names only the own rulings that change a state"),
("|out['ownall']|s.read_marks(p,R,ch,None,kind)|(s.line_cl(ch) if kind=='full' else set())|s.closure(Jr)|s.closure(Jb)","|s.read_marks(p,R,ch,None,kind)|(s.line_cl(ch) if kind=='full' else set())","a differing landed decision names only the own rulings that change a state"),
("        return set().union(set(),*Jr['own'].values())|set().union(set(),*Jb.get('ball',{}).values())","        return set().union(set(),*Jr['own'].values())","bare, own rulings put back that change nothing go unnamed"),
("        return set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values()))|set(J.get('ownall',()))|set(J.get('on',()))","        return set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values()))|set(J.get('on',()))","the blocks below without their own rulings that change nothing"),
("        return set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values()))|set(J.get('ownall',()))|set(J.get('on',()))","        return set(J['mark']).union(set(),*(m for _,_,m,_ in J['states'].values()))|set(J.get('ownall',()))","the blocks below without the set-asides of rulings on their proposals"),
("            c=s.chain(R,X,ch)[0] if X in ch.pins else []","            c=s.chain(R,X,ch)[0]","bare, a landing on a commons the bare charter lacks has a version"),
# draft 17: a judgment's closure (P152), and own rulings only of evidence that reaches the proposal (P154)
("        if key not in M: M[key]=frozenset(s.every_mark(J)|s.read_cl(p,R,ch,below,here,x,kind,J))","        if key not in M: M[key]=frozenset(s.every_mark(J))","a judgment's closure is its own part alone"),
("        marks=lambda J: s.closure(J) if every else set(J['mark'])","        marks=lambda J: s.every_mark(J) if every else set(J['mark'])","the blocks below read for their own part alone, one deep"),
("                if p is not None and s.inforce(c) is not True: out|=s.closure(s.judge_at(s.ctx_of(p,c.at),()))","                if p is not None and s.inforce(c) is not True: out|=set(s.judge_at(s.ctx_of(p,c.at),())['mark'])","the line's marks of each charter block's decision mark alone"),
("        else: out|=s.verdict_marks(p,R,ch,below,x,kind)\n        out|=s.read_marks(p,R,ch,below,kind)","        else: out|=s.verdict_marks(p,R,ch,below,x,kind)","a closure without the blocks below it reads"),
("            if p is not None: out|=s.closure(s.judge_at(s.ctx_of(p,ch.at),()))","            if p is not None and s.inforce(ch) is not True: out|=s.closure(s.judge_at(s.ctx_of(p,ch.at),()))","the line's closure without charter blocks in force bare"),
("        b=s.E[t].body\n        if b['p']==p: return True\n","        b=s.E[t].body\n        return True\n","own rulings of evidence anywhere, reaching the proposal or not"),
("        b=s.E[t].body\n        if b['p']==p: return True\n","        b=s.E[t].body\n","own rulings not of evidence on the proposal that reaches it nowhere"),
("        return b['result']=='fail' and any(can(k,A) or can(t,s.at(k)) for k in carried)","        return False","own rulings not of a fail that silences a pass carried there"),
("        if s.unknown_ev(t,d): return s.bears(t,d,V) or bool(s.silences(t,d,carried))","        if s.unknown_ev(t,d): return s.bears(t,d,V)","bare, own rulings not of unknown evidence that only silences"),
("s.E[t].body['ob']==i and s.touches(t,d,p,R,V) for r in rs}\n        return","s.E[t].body['ob']==i for r in rs}\n        return","bare, own rulings put back of evidence anywhere"),
("s.E[t].body['ob']==i and s.touches(t,d,p,R,V) for r in rs}   # P154","s.E[t].body['ob']==i for r in rs}   # P154","with rulings, own rulings of evidence anywhere"),
# draft 19: a report naming another commons' proposal is judged nowhere, so it adds no marks (verdicts section 6, A314)
("            if p is None or s.E[p].kind!='proposal' or s.cross(j): continue\n            r=s.reach[j]&~(1<<j); out|=marks(","            if p is None or s.E[p].kind!='proposal': continue\n            r=s.reach[j]&~(1<<j); out|=marks(","a report naming another commons' proposal marking its block, or in its closure"),
# draft 20: a tightened rule binds like an oblige/ entry (P250, P251): every rule on the span, and the pin's re-judgment
# whatever the rule, now judging's. Draft 19's two cross mutants are one, block_marks and full_marks being one function
("[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules]","[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules[-1:]]","only the rule in force where judged"),
("[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules]","[s.holds(s.rule_of(r[1],x),p,R,ch,out,True) for r in rules[:1]]","only the rule in force where the proposal was made"),
('        lo=s.left_out(evs,X,h,ch)\n        if a is False','        lo=False\n        if a is False',"a pin judges nothing again (round 4's H2)"),
# draft 21, from round 1: what a pin fixes is kept (P258), mutants of the blocks code as this model loads it. Draft 22
# withdrew P256 (P262) and its three mutants; draft 23 restores its closing half (P265), and them, and adds its freeing
# half as a mutant
bm("            if not s.can_judge(cr) or not s.below_differs(j,X,h,pin.at): continue","            continue","a report's own judgment never read with the blocks below as final (round 3's R1 to R3)"),
bm("            forced[('below',Rs,X)]=(h,pin.at)                                                # the blocks below, as final (P265)","            pass","a synced judgment reads the blocks below as its set has them"),
# draft 24, round 4's C1: the as-final trigger compares only the blocks below not yet final in the report's own line (P270)
bm("        return len(s.back(cr.pins[X])) if c is cr else 1","        return len(s.back(cr.pins[X]))+1 if c is cr else 1","the as-final trigger skips the first block above the report's own line's last pin"),
# draft 24, round 4's comparison (H1): a block below read as final has its marks as fixed at its first pin (P274)
("            if cp is not UNKLINE: return s.block_marks(pb.reach,X,b,cp,kind,every)","            pass","a block below read as final has its marks as its reader's reach has them (round 4's H1)"),
# Not counted, argued here: "a block below whose status alone differs leaves the judgment as made", which drops the
# status from below_differs and keeps first reports and bare statuses. Where a block below has the same first reports
# in the report's reach as at its pin, its status there can differ from its final one only by its own judgments at a
# pin, which only close (P265): matched in the reach, unmatched as final. Read as matched it binds with its standing
# obligations and carries out its proposal; read as unmatched it does neither; so the judgment with it as final is open
# wherever the one as made is, and leaving it out changes no status. Its marks: the bare status is the same both ways,
# so the rulings that make the judgment differ bare are those of the judgment as made. The one exception needs the
# report's reach on a charter line forked from the pin's, holding another first pin of that block; no world here builds
# one. Draft 21 caught it, when the judgment as final could free.
("        a=AND(AND([s.valid[j][1],own[j]['open']]) if j in own else s.valid[j][1] for j in evs if j not in held)","        a=AND(own[j]['open'] if j in own else s.valid[j][1] for j in evs if j not in held)","the judgment with the blocks below as final frees what the own reach closed (P256's freeing half)"),
bm("        return None if P0 is None else ('st',X,b,P0.at)+s.mode_key()","        return None if P0 is None else ('st',X,b,P0.at)","a fixed status kept across modes"),
("        mk=None if key is None else key+s.mode_key()\n        if mk is not None and mk in s.pinmemo: return s.pinmemo[mk]\n        def call(f):","        mk=key\n        if mk is not None and mk in s.pinmemo: return s.pinmemo[mk]\n        def call(f):","a judgment at a pin kept across modes"),
("        c=OR(True if J is None else False if J=='held' else NOT(J[k]) for _,J in js)","        c=OR(True if J is None else False for _,J in js)","a pin forgives what it knew"),
("            if J not in (None,'held'): out|=marks(J)\n",'            pass\n',"a block's marks leave out its pin judgments"),
]
# Draft 20 moved the pin's re-judgment here from the verdicts model; its mutants stay there, as mutants of this code
# (verdicts/mutants.py jm and bm), where scenarios with certified rules and unknown bare lines catch them
# Deleted for draft 17: draft 15's "a charter block's own rulings without set-asides of rulings on its proposal", whose
# code went with line_rulings: a charter block's closure takes its own part from every_mark, whose "on" the mutant "the
# blocks below without the set-asides of rulings on their proposals" removes, caught by A282 and A204's veto set-aside.
# Deleted for draft 10 as equivalent, argued: a charter block whose bare decision is unknown taken as in force, or as a
# checkpoint, where the line before it is as it is (_twin's first branch). There every charter block before it is its own
# twin, so no charter block any evidence or verdict in its reach names differs bare, no block of another commons is a block
# with rulings only, and no block below is unknown: its decision bare is never UNK there. Where the line before it differs,
# bare_block decides, and A215, A217 and A233 catch both readings.
# Deleted as equivalent, each argued: a landing one way only marked without the blocks that make its change differ, and
# carried out one way only unmarked (those blocks make its change, so a marked decision names every mark in them anyway,
# read_marks); matched bare with another change, and matched bare when open with rulings (bare_match is no longer what the
# bare status reads: that is the status in bare mode, and the blocks model's mutants cover its rules); a charter change
# applying bare whatever it started from (its decision's own version applies the same change first, and fails the same);
# and bare, a landing keeping no judgment (where one landed bare, the judgment goes to landed_judgment, never this branch).
# Deleted for draft 17 as equivalent, each argued in docs/judging.md section 11. A decision the charter line changes
# naming only its own rulings (its lm): the line closure names a superset of the line's marks. A side judged where it
# stands bare naming none of its marks: that side's closure, which a differing landed decision names, holds its mark.
# The line closure without charter blocks not in force bare: every differing decision names the line's marks, their
# closures, too. A closure without the charter line: a judgment is read only by one whose line extends its own, a
# verdict's own reach, a pin's and a landing's lines being prefixes, and every differing decision names its whole
# line's closure. A closure without its judgment with the line as it is, and a differing decision naming only that
# judgment's mark: each alone is covered by the other, the half judgment's own part being a part of the full one's, its
# verdict marks a part of the full kind's, and the half closures of the blocks below parts of their full closures. A
# landed judgment's closure without its sides': no judgment the judging model reads is landed; on the verdicts model a
# charter verdict's own reach can be, and its mutant is there.
# Draft 18: round 13's attacker argued the kernel's counterparts of four of these equivalent too (judging section 11).
# The closure without the charter line (C03) and the line closure without charter blocks not in force bare (C13): every
# judgment read is on a prefix of the reader's line, and every differing decision adds its whole line closure and the
# line's marks. The closure without its judgment with the line as it is (C05) and the overlay taking that judgment's
# mark rather than its closure (C21): the overlay adds the half closure, each block's full closure holds its half
# closure, and charter blocks have no blocks below.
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
