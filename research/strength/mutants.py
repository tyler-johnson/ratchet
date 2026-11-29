"""Breaks the report in model.py one rule at a time. The scenarios or the oracle's random worlds in sim.py must notice.
Usage: mutants.py [worlds] [seed]"""
import os, sys, types
import model, sim
SRC=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')).read()
M=[
# section 4: the rule, with only the coalition acting
("        if op=='any': return any(f(x) for x in r[1:])\n        if op=='changes': return not","        if op=='any': return all(f(x) for x in r[1:])\n        if op=='changes': return not","any read as all"),
("        if op=='changes': return not inr(s.n,r[1],r[2]) or f(r[3])\n        if op=='none':","        if op=='changes': return f(r[3])\n        if op=='none':","a changes that misses the name still binds"),
("        if op=='changes': return not inr(s.n,r[1],r[2]) or f(r[3])\n        if op=='none':","        if op=='changes': return True\n        if op=='none':","a changes that holds the name binds nothing"),
("            return g.count(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a),s.gone(r[4],a))>=r[3]","            return g.count(s.eligible(r[2],'rule/'+r[1],K),s.gone(r[4],a))>=r[3]","a ruling a none would count still counts"),
("            return g.count(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a),s.gone(r[4],a))>=r[3]","            return g.count(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a))>=r[3]","count with nobody set apart"),
("            return g.count(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a),s.gone(r[4],a))>=r[3]","            return len(s.eligible(r[2],'rule/'+r[1],K)-s.forbid(r[1],a)-s.gone(r[4],a))>=r[3]","count by seats, not by the count rule"),
("y=g.count((El&set(K))-s.forbid(r[1],a),gn); e=g.count(El,gn)","y=g.count((El&set(K))-s.forbid(r[1],a),gn); e=g.count(El&set(K),gn)","the electorate only those who act"),
("            return y>=1 and y*r[4]>=r[3]*e","            return y*r[4]>=r[3]*e","share-of held by nobody where the electorate counts nothing"),
("            return y>=1 and y*r[4]>=r[3]*e","            return y>=1 and y*r[4]>r[3]*e","share-of needs more than its share"),
("        if op=='by': v=g.at.get(r[1]); return v is not None and v in K and","        if op=='by': v=g.at.get(r[1]); return v is not None and","by holds whether or not its voice acts"),
("            if not f(r[4]): return False\n","","a certified term without its own rule"),
("            return g.count(s.eligible(r[1],'verdict',K),s.gone(r[3],a)|({mk} if mk is not None else set()))>=r[2]","            return g.count(s.eligible(r[1],'verdict',K),s.gone(r[3],a))>=r[2]","the maker one of the judges"),
("        if any(g.has(v,'waive') for v in K): return True\n        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']","        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']","an obligation never waived"),
("        if any(g.has(v,'waive') for v in K): return True\n        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']","        if any(g.has(v,'waive') for v in K): return True\n        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=1","an obligation met by one pass"),
("        if any(g.has(v,'waive') for v in K): return True\n        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']","        if any(g.has(v,'waive') for v in g.live): return True\n        return g.count(s.evid(d,K),s.gone(x['apart'],a))>=x['t']","a waiver by anyone, acting or not"),
("        if a is not None and 'sponsors' in fl: out|=set(g.spons(a))\n","","sponsors apart leaves the sponsors in"),
("        if 'subjects' in fl: out|=s.subj\n","","subjects never set apart"),
("        s.subj=frozenset([g.at[n[5:]]]) if X=='charter' and n.startswith('seat/') and n[5:] in g.at else frozenset()","        s.subj=frozenset()","no change has subjects"),
("            if t[0]=='none' and t[1]==act: out|={v for v in s.g.live if s.inside(v,t[2])}-s.gone(t[3],a)","            if t[0]=='none' and t[1]==act: out|={v for v in s.g.live if s.inside(v,t[2])}","a none's apart ignored when it forbids"),
("            if inr(s.n,r[1],r[2]): s.walk(r[3])","            s.walk(r[3])","every changes read as binding the name"),
# carrying it out: the author, the maker
("        if not makers: return False\n","","a block with no orderer"),
("        if not s.flags&{'author','sponsors'}: au=au[:1]                          # the author matters only where it is set apart\n","        au=au[:1]\n","one author tried though it is set apart"),
("        ms=sorted(makers,key=repr) if s.cert else [min(makers,key=repr)]         # the maker only where it is apart: certified","        ms=[min(makers,key=repr)]","one maker tried under a certified rule"),
("        au=sorted((v for v in K if s.g.has(v,'propose')),key=repr)\n        if not au: return False","        au=sorted(K,key=repr)\n        if not au: return False","an author that can't propose"),
# section 5: the fields
("        needs=[v for v in g.live if whole and not c.carry(g.live-{v},c.orderers-{v})]","        needs=[v for v in g.live if whole and not c.carry(g.live-{v})]","a lost voice still makes blocks"),
("        signed=bool(c.carry(s.signed,c.orderers&s.signed))","        signed=bool(c.carry(s.signed))","the voices that signed take any orderer"),
("        g=s.g; s.signed=frozenset(m.vo(m.seat_of(j)) for j in bits(R) if m.E[j] is not None)&g.live","        g=s.g; s.signed=g.live","every voice signed"),
("                if not any(s.holds(s.rule,L,a,mk) for mk in ms): continue\n","","a veto of what never opens"),
("            v=s.veto; return not(v is not None and s.inside(v,r[2]) and v not in s.gone(r[3],a) and g.has(v,'rule/'+r[1]))","            v=s.veto; return not(v is not None and s.inside(v,r[2]) and g.has(v,'rule/'+r[1]))","a veto from a voice set apart"),
("        stall={v for v in g.live if g.has(v,'oblige')} if X!='charter' else set()","        stall={v for v in g.live if g.has(v,'oblige')}","oblige stalls the charter"),
("                           s.ids(v for v in c.evid(d) if any(g.count({v},c.gone(x['apart'],a))>=1 for a in au)),","                           s.ids(c.evid(d)),","a fail from a voice that couldn't count refutes"),
("        benches=tuple((t[2],s.ids(c.eligible(t[1],'verdict'))) for t in c.leaves if t[0]=='certified')","        benches=tuple((t[2],s.ids(g.live)) for t in c.leaves if t[0]=='certified')","every voice a judge"),
# section 5: each term alone, and the floor
("            return t[3] if any(g.count(s.eligible(t[2],'rule/'+t[1])-s.forbid(t[1],a),s.gone(t[4],a))>=t[3] for a in au) else None","            return t[3]","a count term always possible"),
("                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,-(-t[3]*e//t[4])))","                if y>=1 and y*t[4]>=t[3]*e: out.append(max(1,t[3]*e//t[4]))","share-of's value rounded down"),
("            if any(g.has(v,'waive') for v in g.live): return 1\n            return x['t']","            return x['t']","an obligation's value without its waivers"),
("        if op=='all': return mx([f(x) for x in r[1:]])","        if op=='all': return min([f(x) for x in r[1:]],key=lambda y: -1 if y is None else y)","all's floor its smallest term"),
("        if op=='certified': return mx([vals[r],f(r[4])])","        if op=='certified': return f(r[4])","certified's floor without its judges"),
("        if s.obs: acts.add('waive')\n","","waivers aren't candidates"),
("        for _,d in s.obs: out|=s.evid(d)\n","","givers of passes aren't candidates"),
# section 6: the search
("    for v in C:\n        T=[x for x in S if x!=v]","    for v in C[::-1]:\n        T=[x for x in S if x!=v]","voices removed in falling order of id"),
("        if used+c>limit: return (k,hi)","        if False: return (k,hi)","the search without a limit"),
("        if used+c>limit: return (k,hi)","        if used+c>=limit: return (k,hi)","the limit one set short"),
("    hi=len(S); k=max(lb,1); used=0","    hi=len(S); k=1; used=0","the search from 1, not the floor"),
# section 3: cells
("            for nm in s.g.at: out|={'seat/'+nm,'seat/'+nm+'\\0','root/'+nm,'root/'+nm+'\\0'}\n","","live seats not cut out"),
("            if k.startswith('oblige/') and D(v[1])['commons']==X: out.update(x for x in (D(v[1])['lo'],D(v[1])['hi']) if x is not None)\n","            pass\n","obligations' regions not cut out"),
("        if r is not None: ends(r[1],out)\n        for k,v in st.items():","        for k,v in st.items():","changes ranges not cut out"),
("        if 'sealed' in st and not n.startswith('ended/'): return True\n","","a sealed charter's cells open"),
("        if n.startswith('commons/') and n[8:] in s.commons(): return True          # a commons is never removed, and its entry is {}\n","","an existing commons' entry changes"),
("        if n.startswith('root/') and n[5:] not in s.g.at: return True              # a root/ entry names a live seat\n","","a root at a vacant name"),
("            if out and out[-1][2]==d: out[-1]=(out[-1][0],hi,d)               # equal neighbors merge\n            else: out.append((lo,hi,d))","            out.append((lo,hi,d))","neighbors never merge"),
# section 7: growth
("                sp={v for v in K if g.has(v,'rule') and any(v not in c.forbid(x,a) for x in acts)}","                sp=set()","an admitted seat sponsored by nobody"),
("                sp={v for v in K if g.has(v,'rule') and any(v not in c.forbid(x,a) for x in acts)}","                sp={v for v in K if g.has(v,'rule')}","a sponsor whose ruling a none forbids"),
("                if d.carry(set(K)|{HYP},d.orderers): return True","                if d.carry(set(K),d.orderers): return True","the admitted seat doesn't help confirm itself"),
("                if not c.holds(c.rule,frozenset(K),a,mk): continue\n","","growth without admission"),
("            return any(meets(sc,lo,hi) and (act is None or not any(t[0]=='none' and t[1]==act and t[2]!='subjects' and inr(lo,*t[2]) for t in s.leaves)) for lo,hi in syb)","            return any(meets(sc,lo,hi) for lo,hi in syb)","unlimited roots whose rulings a none forbids"),
("            if many(r[2],r[1]): return r[4]>r[3] or y>=e","            if many(r[2],r[1]): return True","unanimity outgrown"),
("        if op=='met': return syb is not None or all(","        if op=='met': return all(","after growth, obligations still on the coalition alone"),
("            return any(s.holds(s.rule,K,a,None,syb) for a in sorted((v for v in K if s.g.has(v,'propose')),key=repr)+[None])","            return s.holds(s.rule,K,None,None,syb)","after growth, only a root admitted proposes"),
("        control=lambda K: bool(grow(K)) and rc.carry(K,syb=grow(K))","        control=lambda K: rc.carry(K)","control without growth"),
# section 9: question 7
("def qshape(q): return q==('strength',) or","def qshape(q): return (isinstance(q,tuple) and q[:1]==('strength',)) or","question 7 with anything after it"),
("    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),tuple(sorted(I(x) for x in m.line_marks(ch))))","    return (I(ch.at),m.kv(ch),report(m,R),P.kvb(m,ch),())","question 7 without the line's marks"),
]
# Argued equivalent, and so not listed:
# - Trying every author where no term sets one apart, or every maker where no term is certified: the rule reads neither.
# - Merging only equal neighbors on the right: merging is a fold from the lowest name, so either side gives the same cells.
def run(mod,n,seed):
    keep=sim.model; sim.model=mod
    try:
        try: sc=[k for k,v in sim.scenarios() if not v]
        except Exception as x: sc=['the scenarios raised %s: %s'%(type(x).__name__,str(x)[:60])]
        f={}
        if not sc:
            try: f=sim.check(n,seed)
            except Exception as x: f={type(x).__name__:str(x)[:60]}
        return sc,f
    finally: sim.model=keep
if __name__=='__main__':
    if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
    n=int(sys.argv[1]) if len(sys.argv)>1 else 30; seed=int(sys.argv[2]) if len(sys.argv)>2 else 5; alive=[]; by={}; scen=0
    for a,b,name in M:
        assert SRC.count(a)==1,(SRC.count(a),name)
        mod=types.ModuleType('mutant'); mod.__file__=os.path.join(os.path.dirname(os.path.abspath(__file__)),'model.py')
        exec(compile(SRC.replace(a,b),'mutant','exec'),mod.__dict__)
        sc,f=run(mod,n,seed)
        if not sc and not [k for k in f if k!='worlds']: alive.append(name)
        scen+=bool(sc); by[name]=sc[:1] or [k for k in f if k!='worlds'][:1]
        print('%-62s %s'%(name,by[name]),flush=True)
    print(len(M),'mutants:',len(M)-len(alive),'caught,',len(M)-len(alive)-scen,'of them by random worlds alone; unnoticed:',alive)
