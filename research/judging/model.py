"""The rules of docs/judging.md, draft 6: obligations, evidence, rulings, counting and the rule language. Built on
research/blocks/model.py, loaded as it is into a private copy, so nothing there changes. Manifests are dicts; names and
seat names are text. A rule is a tuple: ('all',r..) ('any',r..) ('met',) ('count',action,scope,t,apart)
('share',action,scope,num,den,apart) ('by',seat name,action) ('none',action,scope,apart) ('changes',from,to,r).
A scope is a range of seat names, apart a tuple of 'author', 'sponsors' and 'subjects'. An obligation's definition is
a sorted tuple of pairs (see ob), and its id the digest of that. A voice is the seat that began an unbroken run of entries
at one name: a rotation continues it, and counting and voting work on voices."""
import os, types
_p=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','blocks','model.py')
B=types.ModuleType('blocks'); exec(compile(open(_p).read(),_p,'exec'),B.__dict__)
G,Ev,bits,digest,root_of,apply=B.G,B.Ev,B.bits,B.digest,B.root_of,B.Model.apply
ALL=('',None); SPECIAL=('waive','set-aside'); FLAGS={'author','sponsors','subjects'}
def inr(n,lo,hi): return lo<=n and (hi is None or n<hi)
def rng_ok(lo,hi): return isinstance(lo,str) and (hi is None or isinstance(hi,str) and lo<hi)
def ob(commons,lo='',hi=None,kinds=('test',),scope=ALL,t=1,apart=(),reads=(),floor=(),standing=False,q=''):
    return tuple(sorted(dict(commons=commons,lo=lo,hi=hi,kinds=tuple(kinds),scope=scope,t=t,apart=tuple(apart),reads=tuple(reads),floor=tuple(floor),standing=standing,q=q).items()))
def D(d): return dict(d)
def oid(d): return digest('ob',d)
def ob_ok(d):
    try: x=D(d)
    except Exception: return False
    return set(x)=={'commons','lo','hi','kinds','scope','t','apart','reads','floor','standing','q'} and ob(**x)==d and rng_ok(x['lo'],x['hi']) and rng_ok(*x['scope']) \
        and len(x['kinds'])>0 and isinstance(x['t'],int) and x['t']>=1 and set(x['apart'])<=FLAGS and all(len(f)==4 and (f[0] is None or f[0] in x['reads']) and rng_ok(f[1],f[2]) and f[3] in('full','names') for f in x['floor'])
def rule_ok(r,d=0):
    if not isinstance(r,tuple) or not r or d>7: return False                    # at most 8 deep, the outer term being 1
    op,a=r[0],r[1:]
    if op in('all','any'): return len(a)>0 and all(rule_ok(x,d+1) for x in a)
    if op=='met': return a==()
    if op=='changes': return len(a)==3 and rng_ok(a[0],a[1]) and rule_ok(a[2],d+1)
    if op=='by': return len(a)==2 and all(isinstance(x,str) for x in a) and a[1] not in SPECIAL
    if op not in('count','share','none') or not(isinstance(a[0],str) and a[0] not in SPECIAL and (a[1]=='subjects' or isinstance(a[1],tuple) and len(a[1])==2 and rng_ok(*a[1])) and set(a[-1])<=FLAGS): return False
    if op=='none': return len(a)==3
    if op=='count': return len(a)==4 and isinstance(a[2],int) and a[2]>=1
    return len(a)==5 and isinstance(a[2],int) and isinstance(a[3],int) and 1<=a[2]<=a[3]
LOCKED=('seat/','root/','ended/','commons/','oblige/'); EXACT=('rule/charter','sealed')
def free(lo,hi):
    """The first name in [lo,hi) whose change alone adoption can't refuse, or None."""
    rs=[(p,p[:-1]+chr(ord(p[-1])+1)) for p in LOCKED]+[(n,n+'\0') for n in EXACT]; x=lo
    while True:
        y=x
        for a,b in rs:
            if a<=x<b: x=b
        if y==x: return x if hi is None or x<hi else None
def nones(r,nm):
    """For a single name, the (seats, apart) each action is forbidden from by the none terms that bind it."""
    if r[0] in('all','any'): out={}; [out.setdefault(k,[]).extend(v) for x in r[1:] for k,v in nones(x,nm).items()]; return out
    if r[0]=='changes': return nones(r[3],nm) if inr(nm,r[1],r[2]) else {}
    return {r[1]:[(r[2],r[3])]} if r[0]=='none' else {}
def counted(r):
    """The actions a rule counts toward opening."""
    if r[0] in('all','any'): return set().union(*map(counted,r[1:]))
    if r[0]=='changes': return counted(r[3])
    return {r[2]} if r[0]=='by' else {r[1]} if r[0] in('count','share') else set()
def shape(new,old):
    """What a charter must be to be adopted, but for whether its rule could open, which needs the sponsorship graph."""
    acts={}
    for n,v in new.items():
        if n.startswith('seat/'):
            if not(isinstance(v,tuple) and len(v)==3 and v[0]=='seat'): return False
            acts[n[5:]]=set(v[2])
        if n.startswith('commons/') and v!=('commons',): return False
        if n.startswith('rule/') and not(isinstance(v,tuple) and len(v)==2 and v[0]=='rule' and rule_ok(v[1])): return False
        if n.startswith('ended/') and not(isinstance(v,tuple) and len(v)==3 and v[0]=='ended' and isinstance(v[2],tuple)): return False
        if n.startswith(('root/','lifted/')) and v!=(n.split('/')[0],): return False
        if n.startswith('oblige/') and not(isinstance(v,tuple) and len(v)==2 and v[0]=='oblige' and ob_ok(v[1])): return False
    if any(n.startswith('commons/') and n not in new for n in old): return False
    if any(n.startswith('root/') and 'seat/'+n[5:] not in new for n in new): return False        # a root/ entry names a live seat
    if any(n.startswith('oblige/') and not set(D(v[1])['reads'])<={k[8:] for k in new if k.startswith('commons/')}|{'charter'} for n,v in new.items()): return False
    if 'sealed' in old: return all(n.startswith('ended/') or new.get(n)==old.get(n) for n in set(new)|set(old))
    if 'sealed' in new: return True
    return 'rule/charter' in new and sum('order' in x for x in acts.values())>=1 and sum('propose' in x for x in acts.values())>=1
B.adoptable=shape
def covered(sl,floor):
    """Whether slices cover every slice of a floor, together."""
    for of,lo,hi,v in floor:
        at=lo
        for a,b in sorted(((a,b) for o,a,b,w in sl if o==of and (w=='full' or v=='names')),key=lambda x:x[0]):
            if at is None or a>at: break
            at=None if b is None else max(at,b)
        if not(at is None or hi is not None and at>=hi): return False
    return True
def count(E,roots,S,gone=frozenset()):
    """The largest number of sponsorship paths from roots to S that share no seat: a flow with each seat split in two."""
    S=set(S)-gone; nodes=({x for e in E for x in e}|set(roots)|S)-gone; cap={}; adj={}
    def add(a,b,c): cap[a,b]=cap.get((a,b),0)+c; cap.setdefault((b,a),0); adj.setdefault(a,set()).add(b); adj.setdefault(b,set()).add(a)
    for v in nodes: add(('i',v),('o',v),1)
    for a,b in E:
        if a in nodes and b in nodes and a!=b: add(('o',a),('i',b),1)
    for r in set(roots)-gone: add('s',('i',r),1)
    for v in S: add(('o',v),'t',1)
    f=0
    while True:
        par={'s':None}; q=['s']
        for u in q:
            for w in sorted(adj.get(u,()),key=repr):
                if cap[u,w]>0 and w not in par: par[w]=u; q.append(w)
        if 't' not in par: return f
        v='t'
        while par[v] is not None: cap[par[v],v]-=1; cap[v,par[v]]+=1; v=par[v]
        f+=1
def need(e):
    """The action an event needs."""
    k,b=e.kind,e.body
    if k=='ruling': return b['say'] if b['say'] in SPECIAL else 'rule'
    if k=='evidence': return 'evidence/'+b['kind']
    return {'proposal':'propose','block':'order','obligation':'oblige','vouch':'vouch'}[k]
class Model(B.Model):
    def __init__(s,genesis,evs):
        s.ats={}; s.voices={}; s.fit=True; super().__init__(genesis,[])
        s.fit=shape(s.gen,{}) and not any(n.startswith('ended/') for n in s.gen) and ('sealed' in s.gen or s.could_open(s.root,0))   # as a charter block with nothing before
        for e in evs: s.admit(e)
    def vo(s,x): return s.voices.get(x,x)
    # ---- what is an event
    def covers(s,g,e):
        if e.kind in('share','unshare'): return super().covers(g,e)
        return g['sound'] and (g['max'] is None or e.seq<g['max']) and need(e) in g['acts']
    def could(s,w,i):
        e=s.E[i]
        if e.kind in('share','unshare'): return super().could(w,i)
        ob_=e.body['ob'] if e.kind=='evidence' or e.kind=='ruling' and e.body['say']=='waive' else None
        return s.within(w) and need(e) in s.grants[s.E[w].under]['acts'] and (ob_ is None or s.defined(ob_,s.reach[w]))   # a citer must know the obligation
    def defined(s,i,R):
        """Whether a reach holds a definition with that id: a charter entry on its line, a proposal's list, or an obligation event."""
        if any(n.startswith('oblige/') and oid(v[1])==i for c in s.path(s.line(R)) for n,v in c.state.items()): return True
        return any(s.E[j].kind=='proposal' and any(oid(d)==i for d in s.E[j].body.get('obliges',())) or s.E[j].kind=='obligation' and oid(s.E[j].body['def'])==i for j in bits(R))
    def refs(s,e):
        out=super().refs(e); b=e.body; k=e.kind
        if k=='evidence': out|={x for x in (b['p'],b['base'])+tuple(j for _,j in b['heads']) if x is not None and x!=G}
        if k=='obligation' and b['target'] is not None: out.add(b['target'])
        if k=='vouch' and isinstance(b['seat'],tuple) and len(b['seat'])==3 and b['seat'][1]!=G: out.add(b['seat'][1])
        return out
    def admit(s,e):
        if not s.fit: s.E.append(None); s.reach.append(0); return None              # no event stands on a genesis that can't be adopted
        n=super().admit(e)
        if n is not None and not s.reads(n): s.E[n]=None; s.reach[n]=0; return None
        return n
    def reads(s,n):
        e=s.E[n]; b=e.body; k=e.kind
        if k=='proposal': return all(ob_ok(d) for d in b.get('obliges',())) and (b['commons']=='charter' or isinstance(b.get('base'),str))
        if k=='obligation':
            if not ob_ok(b['def']) or D(b['def'])['commons']=='charter': return False     # nothing a key adds binds the charter
            return s.E[b['target']].kind=='proposal' and not D(b['def'])['standing'] if b['target'] is not None else D(b['def'])['standing']
        if k=='vouch': return isinstance(b['seat'],tuple) and b['seat'] in s.grants
        if k=='ruling':
            t=s.E[b['target']]
            if b['say']=='waive': return t.kind=='proposal' and isinstance(b.get('ob'),str)
            if b['say']=='set-aside': return t.kind=='evidence' or t.kind=='ruling' and t.body['say'] not in SPECIAL
            return t.kind=='proposal'
        if k=='evidence': return b['result'] in('pass','fail','unable') and isinstance(b['kind'],str) and s.at_of(n) is not None
        return True
    def mani(s,j,X):
        """The manifest a base names: a charter block or a valid block event of that commons, or genesis."""
        if X=='charter': return s.gen if j==G else s.blocks[j].state if j in s.blocks else None
        return {} if j==G else s.manifest(s.valid[j][0]) if j in s.valid and s.E[j].body['commons']==X else None
    @staticmethod
    def get(V,of): return V[1] if of is None else V[2].get(of)
    @staticmethod
    def rr(M,lo,hi,view): return root_of({n:(d if view=='full' else True) for n,d in M.items() if inr(n,lo,hi)})
    def at_of(s,n):
        """The version evidence was made on, (commons, proposed, {commons: current}), or None if it is malformed."""
        b=s.E[n].body; p=b['p']
        if p is not None and s.E[p].kind!='proposal': return None
        X=s.E[p].body['commons'] if p is not None else b.get('commons')
        M=s.mani(b['base'],X)
        if M is None: return None
        prop=apply(M,s.E[p].body['change']) if p is not None else M
        if prop is None: return None
        cur={X:M}
        for Y,j in b['heads']:
            if Y in cur or s.mani(j,Y) is None: return None
            cur[Y]=s.mani(j,Y)
        V=(X,prop,cur)
        for of,lo,hi,view,root in b['slices']:
            if view not in('full','names') or not rng_ok(lo,hi) or s.get(V,of) is None or s.rr(s.get(V,of),lo,hi,view)!=root: return None
        s.ats[n]=V; return V
    # ---- seats: sponsors, roots, the graph
    def seat_of(s,j): return s.grants[s.E[j].under]['path'][0]
    def live(s,c): return {s.vo(x) for x in c.live.values()}
    def roots(s,c):
        """The live voices whose names have a root/ entry. A voice that ends is no root."""
        return {s.vo(x) for nm,x in c.live.items() if 'root/'+nm in c.state}
    def graph(s,R,ch):
        key=('graph',R,ch.at)
        if key not in s.memo:
            E={(a,t) for c in s.path(ch)[1:] for t,sp in c.sponsors.items() for a in sp}
            E|={(s.vo(s.seat_of(j)),s.vo(s.E[j].body['seat'])) for j in bits(R) if s.E[j].kind=='vouch' and s.level(j,R,ch)==2}
            s.memo[key]=(frozenset(E),frozenset(s.roots(ch)))
        return s.memo[key]
    def count(s,E,roots,S,gone=frozenset()):
        key=('count',E,roots,frozenset(S),gone)
        if key not in s.memo: s.memo[key]=count(E,roots,S,gone)
        return s.memo[key]
    def yes(s,p,R,ch,a):
        """Voices with a full ruling of an action on a proposal, live where it was made and still."""
        L=s.live(s.line(s.reach[p]))&s.live(ch); out=set()
        for j in bits(R):
            e=s.E[j]
            if e.kind=='ruling' and e.body['target']==p and e.body['say']==a and s.level(j,R,ch)==2 and s.vo(s.seat_of(j)) in L: out.add(s.vo(s.seat_of(j)))
        return out
    def admitted(s,a,ch):
        """A seat's sponsors at admission. Later vouches add paths, never seats to set apart."""
        return set().union(set(),*[c.sponsors.get(a,()) for c in s.path(ch)[1:]])
    def apart(s,fl,p,ch,E):
        a=s.vo(s.seat_of(p)); out=set()
        if 'author' in fl or 'sponsors' in fl: out.add(a)
        if 'sponsors' in fl: out|=s.admitted(a,ch)
        if 'subjects' in fl and s.E[p].body['commons']=='charter':
            chP=s.line(s.reach[p])
            for n,_,_ in s.E[p].body['change']:
                if n.startswith('seat/'): out|={s.vo(c.live[n[5:]]) for c in (ch,chP) if n[5:] in c.live}
        return frozenset(out)
    # ---- the charter: sponsors of the seats a block makes, and whether its rule could open
    def charter_block(s,n):
        c=super().charter_block(n)
        if c is None: return None
        b=s.E[n].body; r=s.reach[n]&~(1<<n); c.sponsors={}
        if b['change']:
            p=b['proposal']; Y=set().union(set(),*[s.yes(p,r,c.up,a) for a in counted(c.up.state['rule/charter'][1])])
            for name,frm,to in b['change']:
                if not name.startswith('seat/') or to is None: continue
                new=('seat',n,name[5:])
                if frm is not None and name[5:] in c.up.live: s.voices[new]=s.vo(c.up.live[name[5:]])     # a rotation continues the voice
                else: c.sponsors[new]=frozenset(Y)
            if 'sealed' not in c.state and not s.could_open(c,r): return None
        return c
    def could_open(s,c,r):
        """Whether the rule could open some change that adoption can't refuse: every live seat making every ruling it
        may, except where a none forbids it, on sponsorship at admission alone, so that only a charter block, or a
        branch in a chain the rule needs, can make it impossible."""
        rule=c.state['rule/charter'][1]; live=set(c.live.values())
        E=frozenset({(a,t) for x in s.path(c)[1:] for t,sp in x.sponsors.items() for a in sp})
        roots=frozenset(s.roots(c)); ends={''}
        def walk(x):
            if x[0] in('all','any'): [walk(y) for y in x[1:]]
            if x[0]=='changes': ends.update(y for y in x[1:3] if y is not None); walk(x[3])
        walk(rule); ends|={D(v[1])[k] for n,v in c.state.items() if n.startswith('oblige/') for k in('lo','hi') if D(v[1])[k] is not None}
        b=sorted(ends); names=[x for x in (free(lo,hi) for lo,hi in zip(b,b[1:]+[None])) if x is not None]
        waivers=frozenset(s.vo(x) for x in live if 'waive' in s.grants[x]['acts'])
        if any(n.startswith('oblige/') and D(v[1])['commons']=='charter' for n,v in c.state.items()) and s.count(E,roots,waivers)<2: return False   # clearing rests on no one voice
        return any(s.best(rule,a,nm,c,E,roots,live,nones(rule,nm)) for a in live if 'propose' in s.grants[a]['acts'] for nm in names)
    def best(s,r,a,nm,c,E,roots,live,no):
        op=r[0]; f=lambda x: s.best(x,a,nm,c,E,roots,live,no); has=lambda x,act: act in s.grants[x]['acts']
        def gone(fl):
            out={s.vo(a)} if 'author' in fl or 'sponsors' in fl else set()
            if 'sponsors' in fl: out|=s.admitted(s.vo(a),c)
            return frozenset(out)
        within=lambda x,sc: sc!='subjects' and inr(x[2],*sc)                       # a single free name has no subjects
        makes=lambda x,act: has(x,'rule') and not any(within(x,sc) and s.vo(x) not in gone(ap) for sc,ap in no.get(act,()))
        if op=='all': return all(map(f,r[1:]))
        if op=='any': return any(map(f,r[1:]))
        if op=='changes': return not inr(nm,r[1],r[2]) or f(r[3])
        if op=='none': return True
        if op=='by': return r[1] in c.live and makes(c.live[r[1]],r[2])
        if op=='met': return True                                                 # two voices may waive every charter obligation
        y=s.count(E,roots,{s.vo(x) for x in live if within(x,r[2]) and makes(x,r[1])},gone(r[-1]))
        return y>=r[3] if op=='count' else y>=1
    # ---- obligations
    def carried(s,X,R,ch,below=None):
        """Proposals carried out on a commons, at a landing only by the blocks below it."""
        if X=='charter': return [s.E[c.at].body['proposal'] for c in s.path(ch)[1:] if s.E[c.at].body['proposal'] is not None]
        if X not in ch.pins: return []
        out=[]
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:below],1):
            if s.status(R,X,bid,ch)=='matched': out+=[s.E[j].body['proposal'] for j in s.reports(bid,h,R,X,ch)]
        return out
    def obligations(s,p,R,ch,below=None):
        """Every obligation on a proposal judged in R, by id, at a landing with standing ones only from blocks below it.
        They only accumulate."""
        key=('obs',p,R,ch.at,below)
        if key in s.memo: return s.memo[key]
        b=s.E[p].body; X=b['commons']; names=[n for n,_,_ in b['change']]; chP=s.line(s.reach[p]); path=s.path(ch)
        touch=lambda d: D(d)['commons']==X and any(inr(n,D(d)['lo'],D(d)['hi']) for n in names)
        span=path[path.index(chP):]                                         # every charter from where it was made to where judged
        stand=lambda d: touch(d) and any('lifted/'+oid(d) not in c.state for c in span)
        out={}
        for c in span:
            for n,v in c.state.items():
                if n.startswith('oblige/') and touch(v[1]): out[oid(v[1])]=v[1]
        for d in b.get('obliges',()): out[oid(d)]=d
        if X!='charter':                                                     # the charter binds only by its entries and the proposal's own list
            for j in bits(R):
                e=s.E[j]
                if e.kind=='obligation' and s.level(j,R,ch)>=1 and (touch(e.body['def']) if e.body['target']==p else e.body['target'] is None and stand(e.body['def'])): out[oid(e.body['def'])]=e.body['def']
            for q in s.carried(X,R,ch,below):
                for d in s.E[q].body.get('obliges',()):
                    if D(d)['standing'] and stand(d): out[oid(d)]=d
        s.memo[key]=out; return out
    # ---- evidence
    def version(s,p,R,ch,below=None):
        """What a proposal is judged on: at landing the block before, otherwise its own base."""
        b=s.E[p].body; X=b['commons']
        if X=='charter': M=ch.state
        elif below is not None: M=s.manifest(s.chain(R,X,ch)[0][below-1])
        else: M=next((s.manifest(x) for x in s.chain(R,X,ch)[0][::-1] if s.manifest(x) is not None and root_of(s.manifest(x))==b['base']),None) if X in ch.pins else None
        prop=None if M is None else apply(M,b['change'])
        if prop is None: return None
        cur={X:M}
        if X!='charter': cur['charter']=ch.state
        for Y in ch.pins:
            if Y!=X: cur[Y]=s.manifest(s.chain(R,Y,ch)[0][-1])
        return X,prop,cur
    def eff(s,j,d):
        """The slices evidence is judged by: its own under a grant to narrow, else everything."""
        e=s.E[j]
        if 'narrow/'+e.body['kind'] in s.grants[e.under]['acts'] and e.body['slices']: return [x[:4] for x in e.body['slices']]   # none named: everything
        return [(None,'',None,'full')]+[(Y,'',None,'full') for Y in D(d)['reads']]
    def match(s,j,sl,V):
        A=s.ats[j]
        return all(s.get(V,of) is not None and s.rr(s.get(A,of),lo,hi,v)==s.rr(s.get(V,of),lo,hi,v) for of,lo,hi,v in sl)
    def made(s,j,V):
        A=s.ats[j]
        return A[0]==V[0] and root_of(A[1])==root_of(V[1]) and all(Y in V[2] and root_of(M)==root_of(V[2][Y]) for Y,M in A[2].items())
    def countable(s,j,d,R,ch,gone):
        e=s.E[j]; b=e.body; x=D(d); seat=s.seat_of(j)
        if b['ob']!=oid(d) or b['kind'] not in x['kinds'] or s.ats[j][0]!=x['commons'] or not inr(seat[2],*x['scope']) or s.vo(seat) in gone: return False
        l=s.level(j,R,ch)
        if not(b['result']=='pass' and l==2 and s.vo(seat) in s.live(ch) or b['result']=='fail' and l>=1 and s.heard(j,R,ch,gone)): return False    # a pass only from a live voice
        sl=s.eff(j,d)
        return all(s.get(s.ats[j],of) is not None for of,_,_,_ in sl) and covered(sl,x['floor'])
    def heard(s,j,R,ch,gone):
        """Whether a voice could count, alone and with the obligation's apart out, where its fail is judged, or under the
        charter before the first charter block on the line that reached it, in that block's reach. Not where its signer
        chose to make it, nor where the block that reached it had already stranded it."""
        v=s.vo(s.seat_of(j)); at=[(R,ch)]
        first=next((c for c in s.path(ch)[1:] if (c.reach>>j)&1),None)
        if first is not None: at.append((first.reach&~(1<<first.at),first.up))
        return any(s.count(*s.graph(X,c),{v},gone)>=1 for X,c in at)
    def state(s,d,p,R,ch,V,aside,waived):
        """An obligation's state on a version, and the evidence current there."""
        x=D(d); E,roots=s.graph(R,ch); gone=s.apart(x['apart'],p,ch,E); i=oid(d)
        ev=[j for j in bits(R) if s.E[j].kind=='evidence' and s.E[j].body['ob']==i and j not in aside and s.countable(j,d,R,ch,gone)]
        sl={j:s.eff(j,d) for j in ev}; res=lambda j: s.E[j].body['result']
        can=lambda j,W: not s.E[j].body.get('unpinned') and s.match(j,sl[j],W)
        contra=lambda j: res(j)=='pass' and any(res(k)=='fail' and (can(j,s.ats[k]) or can(k,s.ats[j])) for k in ev)   # only a pass is silenced
        cur=[j for j in ev if s.made(j,V) or can(j,V) and not contra(j)]
        P=[j for j in cur if res(j)=='pass']; F=[j for j in cur if res(j)=='fail']
        if waived: return 'waived',cur
        if P and F: return 'disputed',cur
        if F: return 'refuted',cur
        return ('met' if s.count(E,roots,{s.vo(s.seat_of(j)) for j in P},gone)>=x['t'] else 'unmet'),cur
    def asides(s,R,ch):
        """Set-asides that apply, by target: full ones, and closing ones of a pass, which can only close."""
        key=('aside',R,ch.at)
        if key not in s.memo:
            out={}
            for j in bits(R):
                e=s.E[j]
                if e.kind=='ruling' and e.body['say']=='set-aside':
                    t=s.E[e.body['target']]; l=s.level(j,R,ch)
                    if l==2 or l==1 and t.kind=='evidence' and t.body['result']=='pass': out.setdefault(e.body['target'],[]).append(j)
            s.memo[key]=out
        return s.memo[key]
    # ---- decisions
    def judge(s,p,R,ch=None,below=None):
        """Obligation states (ruled, bare, mark, current evidence), whether the decision is open, with rulings and without, and its mark."""
        ch=ch or s.line(R); key=('judge',p,R,ch.at,below)
        if key in s.memo: return s.memo[key]
        X=s.E[p].body['commons']; rule=ch.state.get('rule/'+X); out=dict(states={},open=False,bare=False,mark=set(),V=None)
        if below is None:                                                        # carried out by its own block: judged as it landed
            at=s.landed(p,R,ch)
            if at is not None:
                J=s.judge(*at); out=dict(J,open=False,bare=False,mark=set()); s.memo[key]=out; return out
        V=out['V']=s.version(p,R,ch,below)
        if V is None: s.memo[key]=out; return out
        A=s.asides(R,ch)
        for i,d in s.obligations(p,R,ch,below).items():
            w=[j for j in bits(R) if s.E[j].kind=='ruling' and s.E[j].body['say']=='waive' and s.E[j].body['target']==p and s.E[j].body['ob']==i and s.level(j,R,ch)==2]
            st,cur=s.state(d,p,R,ch,V,set(A),bool(w)); bare,_=s.state(d,p,R,ch,V,set(),False)
            mk=set(w)|{r for t,rs in A.items() if s.E[t].kind=='evidence' and s.E[t].body['ob']==i for r in rs} if st!=bare else set()
            out['states'][i]=(st,bare,mk,cur)
        if rule is None or s.level(p,R,ch)!=2 or s.done(p,X,R,ch,below): s.memo[key]=out; return out
        out['open']=s.holds(rule[1],p,R,ch,out,True); out['bare']=s.holds(rule[1],p,R,ch,out,False)
        if out['open']!=out['bare']:
            out['mark']=set().union(set(),*(m for _,_,m,_ in out['states'].values()))|{r for t,rs in A.items() if s.E[t].kind=='ruling' and s.E[t].body['target']==p for r in rs}
        s.memo[key]=out; return out
    def open(s,p,R,ch=None,below=None): return s.judge(p,R,ch,below)['open']
    def done(s,p,X,R,ch,below=None):
        """Carried out: some matched block below makes its change, and it hadn't seen that block reported, or a first
        report of that block names it. At landing too."""
        if super().done(p,X,R,ch,below): return True
        if X=='charter' or X not in ch.pins: return False
        q=s.E[p].body['change']
        return any(s.body[b]['change']==q and s.status(R,X,b,ch)=='matched' and any(s.E[j].body['proposal']==p for j in s.reports(b,h,R,X,ch)) for h,b in enumerate(s.chain(R,X,ch)[0][1:below],1))
    def landed(s,p,R,ch):
        """Where a proposal carried out by a block naming it was judged: the charter block's reach, or its first first report's."""
        X=s.E[p].body['commons']
        if X=='charter':
            for c in s.path(ch)[1:]:
                if s.E[c.at].body['proposal']==p: return (p,c.reach&~(1<<c.at),c.up,None)
            return None
        if X not in ch.pins: return None
        for h,bid in enumerate(s.chain(R,X,ch)[0][1:],1):
            if s.status(R,X,bid,ch)=='matched':
                js=[j for j in s.reports(bid,h,R,X,ch) if s.E[j].body['proposal']==p]
                if js: r=s.reach[js[0]]&~(1<<js[0]); return (p,r,s.line(r),h)
        return None
    def holds(s,r,p,R,ch,J,ruled):
        op=r[0]; E,roots=s.graph(R,ch); f=lambda x: s.holds(x,p,R,ch,J,ruled)
        if op=='all': return all(map(f,r[1:]))
        if op=='any': return any(map(f,r[1:]))
        if op=='met': return all(v[0 if ruled else 1] in('met','waived') for v in J['states'].values())
        if op=='changes': return not any(inr(n,r[1],r[2]) for n,_,_ in s.E[p].body['change']) or f(r[3])
        if op=='by': return r[1] in ch.live and s.vo(ch.live[r[1]]) in s.yes(p,R,ch,r[2])
        subj=s.apart(('subjects',),p,ch,E) if r[2]=='subjects' else None; gone=s.apart(r[-1],p,ch,E)
        inside=lambda x: s.vo(x) in subj if subj is not None else inr(x[2],*r[2])
        if op=='none':
            A=s.asides(R,ch) if ruled else {}
            return not any(s.E[j].kind=='ruling' and s.E[j].body['target']==p and s.E[j].body['say']==r[1] and j not in A and inside(s.seat_of(j)) and s.vo(s.seat_of(j)) not in gone and s.level(j,R,ch)>=1 for j in bits(R))
        y=s.count(E,roots,{x for x in s.yes(p,R,ch,r[1]) if inside(x)},gone)
        if op=='count': return y>=r[3]
        chP=s.line(s.reach[p]); El={s.vo(x) for c in (chP,ch) for x in c.live.values() if inside(x) and 'rule' in s.grants[x]['acts']}
        return y>=1 and y*r[4]>=r[3]*s.count(E,roots|frozenset(s.roots(chP)),El,gone)     # the electorate counts from the roots of both
