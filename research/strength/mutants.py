"""Breaks the report in model.py one rule at a time. The scenarios or the oracle's random worlds in sim.py must notice.
Usage: mutants.py [worlds] [seed]"""
import os, sys, types
import model, sim
SRC=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')).read()
M=[
# section 4: the rule, with only the coalition acting
("        if op=='any': return any(f(x) for x in r[1:])\n        if op=='changes': return not","        if op=='any': return all(f(x) for x in r[1:])\n        if op=='changes': return not","any read as all"),
("        if op=='changes': return not s.chg.binds(r[1],r[2]) or f(r[3])","        if op=='changes': return f(r[3])","a changes that misses the names still binds"),
("            return w.count(Y,s.gone(r[4],a),s.Ey)>=r[3]","            return len(Y-s.gone(r[4],a))>=r[3]","count by seats, not by the count rule"),
("            return w.count(Y,s.gone(r[4],a),s.Ey)>=r[3]","            return w.count(Y,frozenset(),s.Ey)>=r[3]","count with nobody set apart"),
("            return y>=1 and y*r[4]>=r[3]*e","            return y*r[4]>=r[3]*e","share-of held by nobody where the electorate counts nothing"),
("            return y>=1 and y*r[4]>=r[3]*e","            return y>=1 and y*r[4]>r[3]*e","share-of needs more than its share"),
("                El={v for v in w.live if s.inside(v,r[2]) and w.has(v,'rule/'+r[1])}\n                e=w.count(El,s.gone(r[5],a),s.Ey)","                El=Y\n                e=w.count(El,s.gone(r[5],a),s.Ey)","the electorate only those who act"),
("        if op=='by': v=w.at.get(r[1]); return v is not None and v in s.rulers and","        if op=='by': v=w.at.get(r[1]); return v is not None and","by holds whether or not its voice acts"),
("            if not f(r[4]): return False\n","","a certified term without its own rule"),
("            return w.count(Y,s.gone(r[3],a)|{mk},s.Ey)>=r[2]","            return w.count(Y,s.gone(r[3],a),s.Ey)>=r[2]","the maker one of the judges"),
("        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']","        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']","an obligation never waived"),
("        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=x['t']","        if any(w.has(v,'waive') for v in s.C): return True\n        return w.count(s.evid(d,s.C),s.gone(x['apart'],a),s.Ey)>=1","an obligation met by one pass"),
("        if a is not None and 'sponsors' in fl: out|=set(w.apart_spons.get(a,()))\n","","sponsors apart leaves the sponsors in"),
("        if 'subjects' in fl: out|=(s.subj_plus if most else s.subj)\n","","subjects never set apart"),
("            subj={w.at[x[5:]] for x in names if X=='charter' and x.startswith('seat/') and x[5:] in w.at}","            subj=set()","no change has subjects"),
("            if t[0]=='none' and t[1]==act: out|={v for v in s.C if s.inside(v,t[2])}-s.gone(t[3],a,s.mode=='might')","            if t[0]=='none' and t[1]==act: out|={v for v in s.C if s.inside(v,t[2])}","a none's apart ignored when it forbids"),
("        if s.aside: return frozenset()\n","","a set-aside lifts nothing"),
("        s.aside=any(w.has(v,'set-aside') for v in s.C)","        s.aside=True","every coalition sets rulings aside"),
("            if s.binds(r[1],r[2]): s.walk(r[3])","            s.walk(r[3])","every changes read as binding the names"),
# the coalition's own moves
("        s.Ey=w.E|vo if (vouch or mode=='might') else w.E","        s.Ey=w.E","a coalition never vouches"),
("        vo=frozenset((u,x) for u in s.C if w.has(u,'vouch') for x in s.C if u!=x)","        vo=frozenset((u,x) for u in s.C for x in s.C if u!=x)","a voice that may not vouch vouches"),
("        for vouch in ((True,False) if chg.share else (True,)): yield chg,vouch,frozenset()","        yield chg,True,frozenset()","under a share-of, every vouch made"),
("        s.Ee=w.E if mode=='might' else s.Ey; s.Re=w.base if mode=='might' else w.roots","        s.Ee=s.Ey; s.Re=w.roots","might counts the electorate with the coalition's vouches"),
("    bundle=X=='charter' and mentions(st['rule/charter'][1],'subjects')","    bundle=False","no bundles"),
("    Bs=[()]+[(v,) for v in seats]+([tuple(seats)] if len(seats)>1 else [])","    Bs=[()]+([tuple(seats)] if seats else [])","bundles of none or all only"),
("    C=frozenset(C); makers=sorted((v for v in C if w.has(v,'order')),key=repr)","    C=frozenset(C); makers=sorted((v for v in w.live if w.has(v,'order')),key=repr)","any orderer the maker, in the coalition or not"),
("        aa=au if chg.flags&{'author','sponsors'} else au[:1]","        aa=au[:1]","one author tried though it is set apart"),
("        ms=makers if chg.cert else makers[:1]","        ms=makers[:1]","one maker tried under a certified rule"),
("    au=sorted((v for v in C if w.has(v,'propose')),key=repr) if proposer is None else [proposer]","    au=sorted(C,key=repr) if proposer is None else [proposer]","an author that can't propose"),
# section 5: the fields
("                x=three(can(L-{v}),might(L-{v}))","                x=three(can(L-{v}),can(L-{v}))","needs read under can alone"),
("        alone=[v for v in L if can({v})]","        alone=[v for v in L if might({v})]","alone read under might"),
("        signed=three(can(s.signed),might(s.signed))","        signed=three(can(L),might(L))","the voices that signed are every voice"),
("        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None and m.seat_of(j) in live_seats)&w.live","        s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None)&w.live","a key a rotation replaced still signs"),
("                    if op is False: continue\n","","a veto of what never opens"),
("        return frozenset(out-{s.veto})","        return frozenset(out)","a veto's own ruling counts for nothing"),
("            v=s.veto; return not(v is not None and s.inside(v,r[2]) and v not in s.gone(r[3],a) and w.has(v,'rule/'+r[1]))","            v=s.veto; return not(v is not None and s.inside(v,r[2]) and w.has(v,'rule/'+r[1]))","a veto from a voice set apart"),
("        stall=s.stall_alone(X,chg) if X!='charter' and chg.met else []","        stall=s.stall_alone(X,chg) if X!='charter' else []","stall where the rule reads no met"),
("        w=s.w; return [v for v in w.live if w.has(v,'oblige') or s.trap(X,{v},'can')]","        w=s.w; return [v for v in w.live if w.has(v,'oblige')]","only oblige stalls"),
("                if carry(s.w,X,lo,K,mode,extra=None if not ch_.met else (lambda rd,a: s.clears(rd))): s.w.memo[k]=True; break","                if carry(s.w,X,lo,K,mode): s.w.memo[k]=True; break","a proposal's own obligation never needs clearing"),
("                           s.ids(v for v in rd.evid(d,L) if any(w.count({v},rd.gone(x['apart'],a))>=1 for a in au)),","                           s.ids(rd.evid(d,L)),","a fail from a voice that couldn't count refutes"),
("        benches=tuple((t[2],s.ids(v for v in L if inr(w.name(v),*t[1]) and w.has(v,'verdict'))) for t in chg.leaves if t[0]=='certified')","        benches=tuple((t[2],s.ids(L)) for t in chg.leaves if t[0]=='certified')","every voice a judge"),
# section 5: each term's floor, and the floor
("            return t[3] if any(w.count({v for v in L if rd.inside(v,t[2],True) and w.has(v,'rule/'+t[1])}-rd.forbid(t[1],a),rd.gone(t[4],a),rd.Ey)>=t[3] for a in au) else None","            return t[3]","a count term always possible"),
("                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,-(-t[3]*e//t[4])))","                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,t[3]*e//t[4]))","share-of's floor rounded down"),
("            if any(w.has(v,'waive') for v in L): return 1\n            return x['t']","            return x['t']","an obligation's floor without its waivers"),
("        if op=='all': return mx([f(x) for x in r[1:]])","        if op=='all': return min([f(x) for x in r[1:]],key=lambda y: -1 if y is None else y)","all's floor its smallest term"),
("        if op=='certified': return mx([vals[r],f(r[4])])","        if op=='certified': return f(r[4])","certified's floor without its judges"),
("        if any(t[0]=='none' for t in chg.leaves): out|={v for v in L if w.has(v,'set-aside')}\n","","set-aside holders aren't candidates"),
("        if any(t[0] in('count','share','certified','obligation') for t in chg.leaves): out|={v for v in L if w.has(v,'vouch')}\n","","vouchers aren't candidates"),
("            x=D(d); out|={v for v in L if w.has(v,'waive') or (inr(w.name(v),*x['scope']) and any(w.has(v,'evidence/'+k) for k in x['kinds']))}","            x=D(d); out|={v for v in L if inr(w.name(v),*x['scope']) and any(w.has(v,'evidence/'+k) for k in x['kinds'])}","waivers aren't candidates"),
# section 6: the search
("        for v in C:\n            T=[x for x in S if x!=v]","        for v in C[::-1]:\n            T=[x for x in S if x!=v]","voices removed in falling order of id"),
("        if used+c>limit: return (k,hi)","        if False: return (k,hi)","the search without a limit"),
("        if used+c>limit: return (k,hi)","        if used+c>=limit: return (k,hi)","the limit one set short"),
("    k=max(lb,1); used=0","    k=1; used=0","the search from 1, not the floor"),
("            if might(T): unsure=True","            pass","a size passed though might holds"),
("    if not might(frozenset(C)): return None","    if not can(frozenset(C)): return None","never where can fails"),
# section 3: cells
("            for nm in named: out|={'seat/'+nm,'seat/'+nm+'\\0','root/'+nm,'root/'+nm+'\\0'}","            for nm in s.w.at: out|={'seat/'+nm,'seat/'+nm+'\\0','root/'+nm,'root/'+nm+'\\0'}","by-names not cut out"),
("            if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)\n","            pass\n","obligations' regions not cut out"),
("        if r is not None: ends(r[1],out)\n        for k,v in st.items():","        for k,v in st.items():","changes ranges not cut out"),
("    if 'sealed' in st and not n.startswith('ended/'): return True\n","","a sealed charter's cells open"),
("    if n.startswith('commons/') and n[8:] in commons_of(st): return True","    if False: return True","an existing commons' entry changes"),
("    if n.startswith('root/') and n[5:] not in w.at: return True","    if False: return True","a root at a vacant name"),
("            if out and out[-1][2]==d: out[-1]=(out[-1][0],hi,d)               # equal neighbors merge\n            else: out.append((lo,hi,d))","            out.append((lo,hi,d))","neighbors never merge"),
# section 7: growth and capture
("                    sp=list(rulers)\n                    for v in list(sp):","                    sp=[]\n                    for v in list(sp):","an admitted seat sponsored by nobody"),
("                    for x in h: w2.apart_spons[x]=frozenset(nec)","                    pass","under might an admitted root sets nobody apart"),
("                if carry(w,'charter','root/'+nm,C,mode):","                if carry(w,'charter','root/'+nm,C-{v},mode):","the seat being confirmed doesn't help"),
("                if lo in w.at or not carry(w,'charter','seat/'+lo,C,mode): continue","                if lo in w.at: continue","growth without admission"),
("            for v in sorted(w.real,key=s.key):\n                if v in w.up or v not in w.live: continue","            for v in []:\n                if v in w.up or v not in w.live: continue","no rotations"),
("                n=finite(lo,hi) or N","                n=N","every cell unlimited"),
("                    if is_hyp(v) and finite(*next(c for c in cs if c[0]==v[1])) is None: inf=True","                    if is_hyp(v): inf=True","growth in a cell of one name"),
("        return T+Sh+L+3","        return 2","unlimited read as two"),
("        if mode=='might': take=tk()","        if mode=='might': take=False","might never takes the charter"),
("        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]+['seat/'+nm for nm in w.at]+['root/'+nm for nm in w.at]+['rule/charter']","        names=['seat/'+lo for lo,_ in s.growth_cells()]+['root/'+lo for lo,_ in s.growth_cells()]","rule/charter's candidates left out of growth"),
("        if r is not None: scopes(r[1],b)\n        b=sorted(b)","        b=sorted(b)","growth cells not cut at the terms' seats"),
# section 9: question 7
("def qshape(q): return q==('strength',) or","def qshape(q): return (isinstance(q,tuple) and q[:1]==('strength',)) or","question 7 with anything after it"),
("    ch=m.line(R); P.hold(m,{m.kv(ch)})","    ch=m.line(R)","question 7 needs no version"),
("    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))","    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),())","question 7 without the line's marks"),
# section 8: the sentences
("        k=tk[0]; out.append(('One seat alone can amend every clause.' if k==1 else '%d seats acting together can amend every clause.'%k,gr[3] if k==1 else ()))","        k=tk[0]; out.append(('One seat alone can amend every clause.' if k==1 else 'Two seats acting together can amend every clause.',gr[3] if k==1 else ()))","sentence 2 in words"),
("        for v in sorted(common): out.append((\"If this voice's key is lost, nothing can change.\",(v,)))","        for v in sorted(common): out.append((\"If the owner's key is lost, nothing can change.\",(v,)))","sentence 3 in the constitution's old words"),
("    one=lambda vs: 'Any one seat' if set(vs)==set(voices) else 'One seat'","    one=lambda vs: 'Any one seat'","any one seat said of some"),
]
# Argued equivalent, and so not listed:
# - Trying every author where no term sets one apart, or every maker where no term is certified: the rule reads neither.
# - Merging only equal neighbors on the right: merging is a fold from the lowest name, so either side gives the same cells.
# - Trying both vouch choices where no share-of is read: without one, every count only grows with vouches.
def run(mod,n,seed):
    keep=sim.model; sim.model=mod
    try:
        try: sc=[k for k,v in sim.scenarios(False) if not v] or [k for k,v in sim.scenarios() if not v]   # their own values first, then the oracle on them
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
