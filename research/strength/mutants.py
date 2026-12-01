"""Breaks the report in model.py one rule at a time. The scenarios or the oracle's random worlds in sim.py must notice.
Draft 5's own are last, each a rule round 4 found or a byte it fixed. Usage: mutants.py [worlds] [seed]; ONLY=i,j runs
only those; ORACLE=1 runs the scenarios through the oracle too."""
import os, sys, types
import model, sim
SRC=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')).read()
M=[
("        if op=='any': return any(f(x) for x in r[1:])\n        if op=='changes': return not","        if op=='any': return all(f(x) for x in r[1:])\n        if op=='changes': return not",'any read as all'),
("        if op=='changes': return not s.chg.binds(r[1],r[2]) or f(r[3])","        if op=='changes': return f(r[3])",'a changes that misses the names still binds'),
('            return w.count(Y,s.gone(r[4],a),s.Ey)>=r[3]','            return len(Y-s.gone(r[4],a))>=r[3]','count by seats, not by the count rule'),
('            return w.count(Y,s.gone(r[4],a),s.Ey)>=r[3]','            return w.count(Y,frozenset(),s.Ey)>=r[3]','count with nobody set apart'),
("            return y>=1 and y*r[4]>=r[3]*e\n        if op=='certified':","            return y*r[4]>=r[3]*e\n        if op=='certified':",'share-of held by nobody where the electorate counts nothing'),
("            return y>=1 and y*r[4]>=r[3]*e\n        if op=='certified':","            return y>=1 and y*r[4]>r[3]*e\n        if op=='certified':",'share-of needs more than its share'),
("                El={v for v in w.live if s.inside(v,r[2]) and w.has(v,'rule/'+r[1])}\n                e=w.count(El,s.gone(r[5],a),s.Ee,s.Re)",'                El=Y\n                e=w.count(El,s.gone(r[5],a),s.Ee,s.Re)','the electorate only those who act'),
("        if op=='by': v=w.at.get(r[1]); return v is not None and v in s.rulers and","        if op=='by': v=w.at.get(r[1]); return v is not None and",'by holds whether or not its voice acts'),
('            if not f(r[4]): return False\n','','a certified term without its own rule'),
('            return w.count(Y,s.gone(r[3],a)|{mk},s.Ey)>=r[2]','            return w.count(Y,s.gone(r[3],a),s.Ey)>=r[2]','the maker one of the judges'),
("        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']","        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']",'an obligation never waived'),
("        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']","        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=1",'an obligation met by one pass'),
("        if a is not None and 'sponsors' in fl: out|=set((w.most_spons if most else w.apart_spons).get(a,()))\n",'','sponsors apart leaves the sponsors in'),
("        if 'subjects' in fl: out|=(s.subj_plus if most else s.subj)\n",'','subjects never set apart'),
("            subj={w.at[x[5:]] for x in names if X=='charter' and x.startswith('seat/') and x[5:] in w.at}",'            subj=set()','no change has subjects'),
("            if t[0]=='none' and t[1]==act: out|={v for v in s.C if s.inside(v,t[2])}-s.gone(t[3],a,s.mode=='might')","            if t[0]=='none' and t[1]==act: out|={v for v in s.C if s.inside(v,t[2])}","a none's apart ignored when it forbids"),
('        if s.aside: return frozenset()\n','','a set-aside lifts nothing'),
("        s.aside=any(w.has(v,'set-aside') for v in s.C)",'        s.aside=True','every coalition sets rulings aside'),
('            if s.binds(r[1],r[2]): s.walk(r[3])','            s.walk(r[3])','every changes read as binding the names'),
('            made=w.vouched|(vo if vouch else frozenset())','            made=w.vouched','a coalition never vouches'),
("    return frozenset((u,x) for u in C if w.has(u,'vouch') for x in C if u!=x)",'    return frozenset((u,x) for u in C for x in C if u!=x)','a voice that may not vouch vouches'),
("    bundle=X=='charter' and mentions(st['rule/charter'][1],'subjects')",'    bundle=False','no bundles'),
('    Bs=[()]+[(v,) for v in one]+cells','    Bs=[()]','bundles of none or all only'),
("    makers=sorted((v for v in C if w.has(v,'order') and rep(v) and","    makers=sorted((v for v in w.live if w.has(v,'order') and rep(v) and",'any orderer the maker, in the coalition or not'),
("    au=sorted((v for v in C if w.has(v,'propose') and rep(v)),key=w.key) if proposer is None else [proposer]",'    au=sorted((v for v in C if rep(v)),key=w.key) if proposer is None else [proposer]',"an author that can't propose"),
('                x=three(can(L-{v}),might(L-{v}))','                x=three(can(L-{v}),can(L-{v}))','needs read under can alone'),
('            x=three(can({v}),might({v}))\n            if x: alone.append(v)','            x=three(might({v}),might({v}))\n            if x: alone.append(v)','alone read under might'),
('        signed=three(can(s.signed),might(s.signed))','        signed=three(can(L),might(L))','the voices that signed are every voice'),
('        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None and m.seat_of(j) in live_seats)&w.live','        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None)&w.live','a key a rotation replaced still signs'),
('                    if op is False: continue\n','','a veto of what never opens'),
('        return frozenset(out-{s.veto})','        return frozenset(out)',"a veto's own ruling counts for nothing"),
("        if X!='charter' and chg.met:\n            for v in L:","        if X!='charter':\n            for v in L:",'stall where the rule reads no met'),
("        return any(w.has(v,'oblige') for v in K) or s.trap(X,K,mode)","        return any(w.has(v,'oblige') for v in K)",'only oblige stalls'),
("        if op=='met': return all(s.duty(d,a) for _,d in s.chg.obs) and (not s.own or s.clears())","        if op=='met': return all(s.duty(d,a) for _,d in s.chg.obs)","a proposal's own obligation never needs clearing"),
("                           s.ids(v for v in rd.evid(d,L) if any(w.count({v},rd.gone(x['apart'],a))>=1 for a in au)),",'                           s.ids(rd.evid(d,L)),',"a fail from a voice that couldn't count refutes"),
("        benches=tuple((t[2],s.ids(v for v in L if rd_in(w,chg,v,t[1]) and w.has(v,'verdict'))) for t in chg.leaves if t[0]=='certified')","        benches=tuple((t[2],s.ids(L)) for t in chg.leaves if t[0]=='certified')",'every voice a judge'),
("            return t[3] if any(w.count({v for v in L if rd.inside(v,t[2],True) and w.has(v,'rule/'+t[1])}-rd.forbid(t[1],a),rd.gone(t[4],a),rd.Ey)>=t[3] for a in au) else None",'            return t[3]','a count term always possible'),
('                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,-(-t[3]*e//t[4])))','                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,t[3]*e//t[4]))',"share-of's floor rounded down"),
("            if any(w.has(v,'waive') for v in L): return 1\n            return x['t']","            return x['t']","an obligation's floor without its waivers"),
("        if op=='all': return mx([f(x) for x in r[1:]])","        if op=='all': return min([f(x) for x in r[1:]],key=lambda y: -1 if y is None else y)","all's floor its smallest term"),
("        if op=='certified': return mx([vals[r],f(r[4])])","        if op=='certified': return f(r[4])","certified's floor without its judges"),
("        if any(t[0]=='none' for c in s.veto_changes(X,chg.n,w) for t in c.leaves): out|={v for v in L if w.has(v,'set-aside')}   # a none binding n, or n with one seat bundled\n",'',"set-aside holders aren't candidates"),
("        if any(t[0] in('count','share','certified','obligation') for t in chg.leaves): out|={v for v in L if w.has(v,'vouch')}\n",'',"vouchers aren't candidates"),
("                x=D(t[2]); out|={v for v in L if w.has(v,'waive') or (inr(w.name(v),*x['scope'])","                x=D(t[2]); out|={v for v in L if (inr(w.name(v),*x['scope'])","waivers aren't candidates"),
('        for v in C:\n            T=[x for x in S if x!=v]','        for v in C[::-1]:\n            T=[x for x in S if x!=v]','voices removed in falling order of id'),
('        if used+c>limit: return (k,hi)','        if False: return (k,hi)','the search without a limit'),
('        if used+c>limit: return (k,hi)','        if used+c>=limit: return (k,hi)','the limit one set short'),
('    k=max(lb,1); used=0','    k=1; used=0','the search from 1, not the floor'),
('            if might(T): unsure=True','            pass','a size passed though might holds'),
('    if not might(frozenset(C)): return None','    if not can(frozenset(C)): return None','never where can fails'),
("            for nm in named: out|={'seat/'+nm,'seat/'+nm+'\\0','root/'+nm,'root/'+nm+'\\0'}","            for nm in s.w.at: out|={'seat/'+nm,'seat/'+nm+'\\0','root/'+nm,'root/'+nm+'\\0'}",'by-names not cut out'),
("            if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)\n",'            pass\n',"obligations' regions not cut out"),
('            if r is not None: ends(r[1],out)\n','','changes ranges not cut out'),
("    if 'sealed' in st and not n.startswith('ended/'): return True\n",'',"a sealed charter's cells open"),
("    if n.startswith('commons/') and n[8:] in commons_of(st): return True",'    if False: return True',"an existing commons' entry changes"),
("    if n.startswith('root/') and n[5:] not in w.at: return True",'    if False: return True','a root at a vacant name'),
('            if out and out[-1][2]==d: out[-1]=(out[-1][0],hi,d)               # equal neighbors merge\n            else: out.append((lo,hi,d))','            out.append((lo,hi,d))','neighbors never merge'),
('            for v in sorted(w.real,key=s.key):\n                if v in w.up: continue','            for v in []:\n                if v in w.up: continue','no rotations'),
('                n=finite(lo,hi) or N','                n=N','every cell unlimited'),
('        return T+Sh+L+3','        return 2','unlimited read as two'),
("        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]+['seat/'+nm for nm in w.at]+['root/'+nm for nm in w.at]+['rule/charter']","        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]","rule/charter's candidates left out of growth"),
('        if r is not None: scopes(r[1],b)\n        b=sorted(b)','        b=sorted(b)',"growth cells not cut at the terms' seats"),
("def qshape(q): return q==('strength',) or","def qshape(q): return (isinstance(q,tuple) and q[:1]==('strength',)) or",'question 7 with anything after it'),
('    ch=m.line(R); P.hold(m,{m.kv(ch)})','    ch=m.line(R)','question 7 needs no version'),
('    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))','    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),())',"question 7 without the line's marks"),
("        k=tk[0]; out.append(('One seat alone can amend every clause.' if k==1 else '%d seats acting together can amend every clause.'%k,gr[3] if k==1 else ()))","        k=tk[0]; out.append(('One seat alone can amend every clause.' if k==1 else 'Two seats acting together can amend every clause.',gr[3] if k==1 else ()))",'sentence 2 in words'),
('        for v in sorted(common): out.append(("If this voice\'s key is lost, nothing can change.",(v,)))','        for v in sorted(common): out.append(("If the owner\'s key is lost, nothing can change.",(v,)))',"sentence 3 in the constitution's old words"),
("    one=lambda vs: 'Any one seat' if set(vs)==set(voices) else 'One seat'","    one=lambda vs: 'Any one seat'",'any one seat said of some'),
("                El={v for v in w.real if s.inside(v,r[2]) and w.has(v,'rule/'+r[1],orig=True)}; g=s.gone(r[5],a,True)","                El={v for v in w.live if s.inside(v,r[2]) and w.has(v,'rule/'+r[1],orig=True)}; g=s.gone(r[5],a,True)","might's electorate holds the seats the coalition admitted"),
("                El={v for v in w.real if s.inside(v,r[2]) and w.has(v,'rule/'+r[1],orig=True)}; g=s.gone(r[5],a,True)","                El={v for v in w.real if s.inside(v,r[2]) and w.has(v,'rule/'+r[1])}; g=s.gone(r[5],a,True)","might's electorate with the capabilities its rotations give"),
('                return y>=1 and y*r[4]>=r[3]*e and y*(r[4]-r[3])>=r[3]*i','                return y>=1 and y*r[4]>=r[3]*e',"no bound for the electorate's silent roots"),
('                i=len({v for v in El-C-g if v in w.roots0 and v not in w.outs})','                i=len({v for v in El-C-g if v in w.roots0})','silent roots counted though an edge leaves them'),
("        if a is not None and 'sponsors' in fl: out|=set((w.most_spons if most else w.apart_spons).get(a,()))","        if a is not None and 'sponsors' in fl: out|=set(w.apart_spons.get(a,()))","might's electorate sets apart only the sponsors it must"),
('            s.mustm[X]=frozenset(e for j,e in s.vj.items() if (mask>>j)&1)','            s.mustm[X]=frozenset()',"a block must cite no vouch, not even the line's"),
("        cites=['full']+(['min'] if","        cites=['full']+([] if",'the closure never cites only what it must'),
('            if res[0] and not internal(w,C)<=w.vouched: w=w.vouch(C)','            pass','a vouch a step made is gone at the next'),
('    Bs=[()]+[(v,) for v in one]+cells','    Bs=[()]+[(v,) for v in one]','no bundle of a cell the coalition admitted'),
("    if n=='kernel' and len(w.m.kernels)==1: return True                        # an entry names only the one version the ledger lists\n",'',"the kernel cell ignores genesis's version list"),
('        if not any(c.met for c in chs): return None\n','','a commons stalls though no cell reads met'),
("        if any(w.has(v,'waive') for v in w.live-K): return False\n",'','a stall another voice can waive'),
('            s.w.memo[k]=any(carry(w,X,lo,frozenset(K)&w.able,mode,own=True) is not None for w in s.worlds(X) for lo in s.breaks(X))','            s.w.memo[k]=any(carry(w,X,lo,frozenset(K)&w.able,mode,own=True) is not None and (not Change(w,X,(lo,)).met or Reading(Change(w,X,(lo,)),frozenset(K)&w.able,mode).clears()) for w in s.worlds(X) for lo in s.breaks(X))',"a proposal's own obligation cleared wherever its rule reads met"),
("            if s.mode=='can' and any(g.has(v,'evidence/'+k) for v in out): continue\n",'',"a pass of a kind another holds clears a stall's obligation"),
("        lb=max(1 if any(w.has(v,'oblige') for v in L) else min(lbs),len([v for v in L if w.has(v,'waive')]))","        lb=1 if any(w.has(v,'oblige') for v in L) else min(lbs)","the stall's floor without the waive holders"),
('                if f is not None: lbs.append(max(1,f))','                if f is not None and c.met: lbs.append(max(1,f))',"the stall's floor only over cells that read met"),
('        if s.bundling(X):\n            base=','        if False:\n            base=','vetoes only where a none binds n alone'),
('                if not s.may_veto(X,n,v): continue',"                if not w.has(v,'rule'): continue","veto-unsure for a voice that can't veto"),
('        for i,d in (chg.obs if chg.rule is not None else ()):','        for i,d in chg.obs:','duties on a commons with no rule'),
("        if any(t[0]=='share' and 'subjects' in t[5] for t in chg.leaves) and X=='charter': out|=set(L)\n","        if any(t[0]=='share' and 'subjects' in t[5] for t in chg.leaves) and X=='charter': out|=set(L)\n        for _,d in chg.obs:\n            x=D(d); out|={v for v in L if w.has(v,'waive') or (inr(w.name(v),*x['scope']) and any(w.has(v,'evidence/'+k) for k in x['kinds']))}\n","candidates from obligations the rule doesn't read"),
("            elif t[0]=='certified': out|={v for v in L if (t[1]=='subjects' or inr(w.name(v),*t[1])) and w.has(v,'verdict')}","            elif t[0]=='certified': out|={v for v in L if inr(w.name(v),*t[1]) and w.has(v,'verdict')}","a certified term's by read as a range where it is subjects"),
('        if not stops: return None','        if False: return None','a stall of a commons whose cells that read met nobody carries out'),
('    return lambda v: (1,v[1],v[2]) if is_hyp(v) else (0,I(v))','    return lambda v: (0,v[1],v[2]) if is_hyp(v) else (1,I(v))',"admitted seats before the reach's voices"),
('        aa=au if chg.flags&{\'author\',\'sponsors\'} or sh else au[:1]','        aa=au[:1] if not sh else au','one author tried though it is set apart'),
('        ms=makers if chg.cert or sh else makers[:1]','        ms=makers if sh else makers[:1]','one maker tried under a certified rule'),
('v not in s.gone(r[3],a,s.mode==\'might\') and w.has(v,\'rule/\'+r[1]))','w.has(v,\'rule/\'+r[1]))','a veto from a voice set apart'),
('                res=go(w,\'seat/\'+lo,rulers=sp,change=','                res=go(w,\'seat/\'+lo,rulers=[],change=','an admitted seat sponsored by nobody'),
('                if v in w.roots or not rep(v) or not go(w,\'root/\'+w.nm[v]): continue','                if v in w.roots or not rep(v) or not go(w,\'root/\'+w.nm[v]) or not is_hyp(v): continue','might confirms only the seats it admitted'),
('                if lo in w.at or not go(w,\'seat/\'+lo): continue','                if lo in w.at: continue','might admits without carrying the admission'),
('                if is_hyp(v) and finite(*next(c for c in cs if c[0]==v[1])) is None: inf=True','                if is_hyp(v): inf=True','growth in a cell of one name'),
('        took=go(w,\'rule/charter\')\n','        took=False\n','might never takes the charter'),
('                e=w.count(El,g,s.Ee|s.chainv(mk),s.Re)','                e=w.count(El,g,s.Ee|s.chainv(mk),w.roots)','might\'s electorate counted from the roots the coalition confirmed'),
('            s.Ee=w.Esp0|w.must(chg.X)                                           # the electorate on what every block must cite, certified too','            s.Ee=w.E0 if chg.cert else w.Esp0|w.must(chg.X)','might\'s certified electorate on the whole graph (round 3\'s H3)'),
('        cs=(cite,) if cite is not None else (\'full\',\'min\') if chg.share and w.droppable(X) or chg.met and w.obl_record(X) else (\'full\',)','        cs=(cite,) if cite is not None else (\'full\',)','can never cites only what it must'),
('                    if v not in w.up: mask|=w.chainm.get(v,0)','                    pass','can\'s narrow citation leaves out K\'s chains (round 3\'s H4)'),
('+[base[:2]+(\'rotate\',base[3])]+[(base[0],\'rest\',\'rotate\',base[3])]+','+[(base[0],\'rest\',\'rotate\',base[3])]+','can never rotates before it admits, but for the voices it took over'),
('[base[:3]+(cf,) for cf in (\'own\',\'mine\',None)]','[base[:3]+(cf,) for cf in (\'mine\',None)]','can never confirms only K\'s own seats'),
('[(base[0],sp)+base[2:] for sp in (\'fall\',\'all\')]+[base[:2]+(\'rotate\',base[3])]+[(base[0],\'rest\',\'rotate\',base[3])]+','[base[:2]+(\'rotate\',base[3])]+','can sponsors an admission one way only'),
('                    if got[\'took\'] is None: got[\'took\']=tk(w)','                    pass','can tries the take only at the start'),
('                if confirms==\'own\' and v not in C or confirms==\'mine\' and not is_hyp(v): continue','                if v not in C or confirms==\'mine\' and not is_hyp(v): continue','the closure confirms only the coalition\'s seats'),
('            R=frozenset(v for v in C if any(w.has(v,\'rule/\'+a) for a in anyr)); hs=[x for x in w.live if is_hyp(x)]','            R=frozenset(v for v in K if any(w.has(v,\'rule/\'+a) for a in anyr)); hs=[x for x in w.live if is_hyp(x)]','might\'s admission edges only from the voices K started with'),
('            out[lo]=frozenset(u for u in R if carry(w,\'charter\',\'seat/\'+lo,C,\'might\',rulers=set(C)-{u},subj0=()) is None)','            out[lo]=frozenset(u for u in R if carry(w,\'charter\',\'seat/\'+lo,C-{x for x in C if is_hyp(x) and x[1]==lo},\'might\',rulers=set(C)-{u}-{x for x in C if is_hyp(x) and x[1]==lo},subj0=()) is None)','might\'s needed sponsors found without the cell\'s own seats ruling'),
('            for x in hs: w.spons[x]=w.most_spons[x]=R; w.apart_spons[x]=frozenset(nec.get(x[1],())) if nec else frozenset()','            for x in hs: w.spons[x]=w.most_spons[x]=R; w.apart_spons[x]=R','might sets apart every possible sponsor of an admitted seat on K\'s side (round 3\'s H1)'),
('        if not nec: return (inf,took)','        return (inf,took)','might\'s second run left out'),
('        if m.judge1(p,R,m.line(R),None,False,(m.vo(sm[0]),False))[\'open\'] is not True: return None','        pass','a witness kept though its decision isn\'t open'),
('    replay=mode==\'can\' and check and w.bk is not None','    replay=mode==\'can\' and check and w.bk is not None and X==\'charter\'','a decision off the charter shown by its reading alone'),
('            if set(x[0])<=ids and (proposer is None','            if set(x[0])&ids and (proposer is None','a witness serves any coalition it shares a voice with'),
('                if s.glimit is not None and s.gsteps>s.glimit:','                if s.glimit is not None and s.gsteps>=0:','growth stops before it starts'),
('                e=w.count(El,g,s.Ee|s.chainv(mk),s.Re)','                e=w.count(El,g,s.Ee|s.chainv(*s.C),s.Re)','might\'s electorate reaches every chain of K\'s'),
('        sh=mode==\'might\' and chg.share ','        sh=False and chg.share ','might reads only the first proposer and maker under a share-of'),
('        vs=(False,True)                                                         # no new vouch first: the witness is shortest','        vs=(True,)','can always vouches'),
('            s.Ee=w.Esp0|w.must(chg.X)                                           # the electorate on what every block must cite, certified too','            s.Ee=s.Ey','might counts the electorate with the coalition\'s vouches'),
# draft 5
("            mask=getattr(s.ch,'reach',0) or 0\n            s.mustm[X]=","            mask=getattr(s.ch,'reach',0) or 0\n            if X!='charter':\n                b_=s.m.chain(s.R,X,s.ch)[0][-1]\n                if b_!=G: mask|=s.m.reach[min(j for j in s.m.valid if s.m.valid[j][0]==b_)]\n            s.mustm[X]=","a block must cite the lowest report of its commons' head (round 4's H1)"),
('    for h in range(len(have),len(full)):','    if len(have)<len(full): return None\n    for h in range(len(have),len(full)):','a maker never reports a block again'),
("        if X=='charter': return [s.w]\n        if X not in s.wx:","        if True: return [s.w]\n        if X not in s.wx:",'off the charter, only the charter in force (round 4\'s H2)'),
("x.makerok=frozenset(v for v in x.able if v in w.makerok and w.lbm[v]<=c.height)","x.makerok=frozenset(v for v in x.able if v in w.makerok)",'a maker judged under an older charter whatever its chain saw'),
('            if f is not None: lbs.append(f)\n        lb=min(lbs) if lbs else None; cands&=L','            if f is not None and c is chg: lbs.append(f)\n        lb=min(lbs) if lbs else None; cands&=L','the floor read under the charter in force alone'),
("        s.glob=s; s.cid=ch.at; s.able=s.live-s.stuck ","        s.glob=s; s.cid=ch.at; s.able=s.live-s.stuck-s.branched ",'a branched key acts nowhere (round 4\'s C2, draft 5\'s first reading)'),
("(X=='charter' or v in w.makerok or is_hyp(v) or v in w.up)","(True or v in w.makerok or is_hyp(v) or v in w.up)",'a branched maker off the charter'),
("    pt=min(top,key=lambda j: I(j).encode()) if top else None","    pt=max(js) if js else None",'a branched key chains on from its last event, branch or no'),
(" or chg.met and w.obl_record(X) else ('full',)"," else ('full',)",'can cites only what it must for a share-of alone'),
("            if set(x[0])<=ids and (proposer is None or x[2]==proposer) and","            if set(x[0])<=ids and proposer is None and",'a fixed proposer served by no witness found before (round 4\'s C3)'),
("and (proposer is None or x[2]==proposer) and (not cur or x[3] is None): return x[:2]","and (proposer is None or x[2]==proposer): return x[:2]",'a veto read through a witness judged under an older charter'),
("        if any(t[0]=='none' for c in s.veto_changes(X,chg.n,w) for t in c.leaves): out|={v","        if any(t[0]=='none' for t in chg.leaves): out|={v",'set-aside holders candidates only where a none binds n alone (blind B3)'),
("    if n.startswith('ended/') and n[6:] not in w.ended: return True           # an entry names a seat of that name the line ended\n",'','an ended/ cell open though no seat of its name ended (round 4\'s L1)'),
("            for nm in s.w.ended: out|={'ended/'+nm,'ended/'+nm+'\\0'}\n",'','ended seats\' names not cut out'),
("                if seats[0]+n>GSEATS or len('seat/'+lo)+n-1>NAMECAP: s.stopped=True; continue","                pass",'no limit on the seats a closure admits (round 4\'s H3)'),
("            if s.gsteps-start>s.climit: raise Stopped()\n            return carry(w,'charter',n,C,'might') is not None","            return carry(w,'charter',n,C,'might') is not None",'a might closure without a carrying limit'),
("                    if s.stopped and stop[0] is None: stop[0]=n[0]-1\n",'','growth silent on a closure the limit stopped'),
("                tuple(sorted(wits,key=cbor)))","                tuple(sorted(wits,key=repr)))",'witnesses listed by repr, not bytes (round 4\'s W1)'),
("            if (vs,act) not in said and bk.say(vs,p,act) is not None:","            if bk.say(vs,p,act) is not None:",'a veto\'s ruling made again (W6)'),
("    if cert:\n        for v in C:","    if V.has_cert(rule) or any(t[0]=='certified' for t in terms_of(rule,[])):\n        for v in C:",'verdicts wherever the rule has a certified term (W3)'),
("        s.nobody='stall'\n","        s.nobody='nobody-holds-this'\n",'the stall\'s kind the old name (W4)'),
]
# Argued equivalent, and so not listed:
# - Trying every author where no term sets one apart, or every maker where no term is certified: the rule reads neither.
# - Merging only equal neighbors on the right: merging is a fold from the lowest name, so either side gives the same cells.
# - Trying every seat of an admitted cell as proposer, maker or a bundle of one: they are alike (strength section 7), and
#   the model's second node stands for the rest of the cell, so reading it sets apart more and helps nothing.
# Kept in the list, not caught by a value, and why (draft 5's run: mutants.py 20 5, in shards, and the mutants a new
# scenario was written for run again after it):
# - Caught by the model's own replay, which no value then shows: breaks of `can`'s reading or of its closure's abstract
#   world ("share-of held by nobody where the electorate counts nothing", "the electorate only those who act", "a pass of
#   a kind another holds clears a stall's obligation", "can's narrow citation leaves out K's chains", "a vouch a step made
#   is gone at the next"). A reading that holds is a candidate; its events are replayed on the verdicts model and a
#   strategy that fails there is dropped (strength section 4), so no value moves: that is S1's point. "a witness kept
#   though its decision isn't open" removes that guard, and A421, where the record stops a replay, now catches it.
# - Equivalent: "might's electorate holds the seats the coalition admitted" (that electorate is counted from the reach's
#   roots on its must-cite edges, where an admitted seat has no root and no edge in, so it adds no path); "a commons stalls
#   though no cell reads met" (no cell then makes the stall stop anything, and the stall is null by that rule too).
# - Not equivalent in principle, and no scenario, random world or bounded search parts it from the model: "might's
#   electorate with the capabilities its rotations give". It counts, at the closure's fixed point, voices K rotated with
#   the action the rotation gave them, which a strategy that didn't rotate them doesn't have, so lemma 2's monotonicity
#   fails for it. Each such voice is also on K's side, holds `rule/set-aside` and is set apart there only where it is in
#   the electorate, so it lowers `might` only where a voice of K's side the electorate doesn't hold (a seat K admitted, a
#   bundled subject, or a sponsor set apart for the electorate alone) takes the one path it would use on K's side. Every
#   such world built for round 4 put that voice into the unrotated strategy's own electorate too, or set it apart on its
#   own side, and the strategy then held no more than the mutant reads. Open (strength section 15).
# - Draft 4's other three, "admitted seats before the reach's voices", "might's electorate reaches every chain of K's"
#   and "might reads only the first proposer and maker under a share-of", are caught by round 4's worlds: A429, A418 and
#   A424. Draft 5's own that a first scenario missed are caught by worlds written for them: A432's second, A433, A434 and
#   A435. A422's four worlds hold the branched-key rule: a voice acts from a clean tip, makes no block off the charter,
#   and acts nowhere where every block must cite both branches.
def module(i):
    """The i-th mutant of model.py, as a module of its own."""
    a,b,name=M[i]; assert SRC.count(a)==1,(SRC.count(a),name)
    mod=types.ModuleType('mutant%d'%i); mod.__file__=os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')
    exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__); mod.NAME=name; return mod
def run(mod,n,seed):
    keep=sim.model; sim.model=mod
    try:
        try:
            sc=[k for k,v in sim.scenarios(False,stop=True) if not v]          # their own values, to the first that fails
            if not sc and os.environ.get('ORACLE'): sc=[k for k,v in sim.scenarios(stop=True) if not v]   # then the oracle on them
        except sim.Failed as x: sc=[str(x)]
        except Exception as x: sc=['the scenarios raised %s: %s'%(type(x).__name__,str(x)[:60])]
        f={}
        if not sc:
            try: f=sim.check(n,seed)
            except Exception as x: f={type(x).__name__:str(x)[:60]}
        return sc,f
    finally: sim.model=keep
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
    n=int(sys.argv[1]) if len(sys.argv)>1 else 30; seed=int(sys.argv[2]) if len(sys.argv)>2 else 5; alive=[]; by={}; scen=0; ran=0
    only=os.environ.get('ONLY')
    for i,(a,b,name) in enumerate(M):
        assert SRC.count(a)==1,(SRC.count(a),name)
        if only is not None and str(i) not in only.split(','): continue
        mod=types.ModuleType('mutant'); mod.__file__=os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')
        exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        sc,f=run(mod,n,seed); ran+=1
        if not sc and not [k for k in f if k!='worlds']: alive.append(name)
        scen+=bool(sc); by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
        print('%2d %-62s %s'%(i,name,by[name]),flush=True)
    print(ran,'mutants:',ran-len(alive),'caught,',ran-len(alive)-scen,'of them by random worlds alone; unnoticed:',alive)
