"""An independent reader of events.json: its own CBOR, ids and signatures, from docs/formats.md alone.
Slow arithmetic on purpose, so it shares nothing with the kernel but the document."""
import hashlib, json, os, sys
# ---- bytes
class Bad(Exception): pass
def read(b,i=0,d=0):
    if i>=len(b): raise Bad('short')
    major,code=b[i]>>5,b[i]&31; i+=1
    if major==7:
        if code in (20,21,22): return {20:False,21:True,22:None}[code],i
        raise Bad('simple')
    if code<24: n=code
    elif code<28:
        w=1<<(code-24)
        if i+w>len(b): raise Bad('short')
        n=int.from_bytes(b[i:i+w],'big'); i+=w
        if n<(24 if w==1 else 1<<(4*w)): raise Bad('long')
    else: raise Bad('length')
    if major<2:
        if n>=1<<63: raise Bad('range')
        return (n if major==0 else -1-n),i
    if major<4:
        if i+n>len(b): raise Bad('short')
        s=b[i:i+n]; i+=n
        if major==2: return s,i
        try: return s.decode('utf-8'),i
        except UnicodeDecodeError: raise Bad('utf-8')
    if major==6: raise Bad('tag')
    if d>=32: raise Bad('deep')
    if major==4:
        out=[]
        for _ in range(n): v,i=read(b,i,d+1); out.append(v)
        return out,i
    out={}; last=None
    for _ in range(n):
        s=i; k,i=read(b,i,d+1)
        if isinstance(k,bool) or not isinstance(k,(int,bytes,str)): raise Bad('key')
        if last is not None and b[s:i]<=last: raise Bad('order')
        last=b[s:i]; out[k],i=read(b,i,d+1)
    return out,i
def decode(b):
    v,i=read(b)
    if i!=len(b): raise Bad('trailing')
    return v
pae=lambda t,b: b'DSSEv1 %d %s %d %s'%(len(t),t.encode(),len(b),b)
digest=lambda t,b: b'\1'+hashlib.sha256(pae(t,b)).digest()
T='application/vnd.ratchet.%s.v1+cbor'
# ---- Ed25519, cofactored
p=2**255-19; L=2**252+27742317777372353535851937790883648493; D=-121665*pow(121666,-1,p)%p
def ed_add(P,Q):
    (a,b),(c,d)=P,Q; k=D*a*b*c*d%p
    return (a*d+b*c)*pow(1+k,-1,p)%p,(b*d+a*c)*pow(1-k,-1,p)%p
def times(add,n,P,zero):
    R=zero
    while n:
        if n&1: R=add(R,P)
        P=add(P,P); n>>=1
    return R
def ed_point(s):
    n=int.from_bytes(s,'little'); sign=n>>255; y=n&(2**255-1); y%=p
    x2=(y*y-1)*pow(D*y*y+1,-1,p)%p; x=pow(x2,(p+3)//8,p)
    if (x*x-x2)%p: x=x*pow(2,(p-1)//4,p)%p
    if (x*x-x2)%p: raise Bad('point')
    return (p-x if x&1!=sign else x)%p,y
B=ed_point(bytes.fromhex('58'+'66'*31)); Z=(0,1)
def ed_ok(pub,msg,sig):
    R,s=sig[:32],int.from_bytes(sig[32:],'little')
    if s>=L: return False
    k=int.from_bytes(hashlib.sha512(R+pub+msg).digest(),'little')%L
    A=ed_point(pub); m=lambda n,P: times(ed_add,n,P,Z)
    left=m(8,m(s,B)); right=m(8,ed_add(ed_point(R),m(k,A)))
    return left==right
# ---- P-256
q=2**256-2**224+2**192+2**96-1; N=0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551
b256=0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b
G=(0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296,0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5)
def p_add(P,Q):
    if P is None: return Q
    if Q is None: return P
    if P[0]==Q[0]:
        if (P[1]+Q[1])%q==0: return None
        l=(3*P[0]*P[0]-3)*pow(2*P[1],-1,q)%q
    else: l=(Q[1]-P[1])*pow(Q[0]-P[0],-1,q)%q
    x=(l*l-P[0]-Q[0])%q; return x,(l*(P[0]-x)-P[1])%q
def p_ok(pub,msg,sig):
    if pub[0] not in (2,3): return False
    x=int.from_bytes(pub[1:],'big'); y2=(x**3-3*x+b256)%q; y=pow(y2,(q+1)//4,q)
    if y*y%q!=y2 or x>=q: return False
    if y&1!=pub[0]&1: y=q-y
    r,s=int.from_bytes(sig[:32],'big'),int.from_bytes(sig[32:],'big')
    if not(0<r<N and 0<s<N): return False
    e=int.from_bytes(hashlib.sha256(msg).digest(),'big'); w=pow(s,-1,N)
    P=p_add(times(p_add,e*w%N,G,None),times(p_add,r*w%N,(x,y),None))
    return P is not None and P[0]%N==r
ok=lambda key,msg,sig: {1:ed_ok,2:p_ok}[key[0]](key[1],msg,sig)
# ---- writing bytes again, for ids and roots
def head(major,n):
    if n<24: return bytes([major<<5|n])
    for w,c in ((1,24),(2,25),(4,26),(8,27)):
        if n<1<<(8*w): return bytes([major<<5|c])+n.to_bytes(w,'big')
def enc(v):
    if v is None: return b'\xf6'
    if v is True: return b'\xf5'
    if v is False: return b'\xf4'
    if isinstance(v,int): return head(0,v) if v>=0 else head(1,-1-v)
    if isinstance(v,bytes): return head(2,len(v))+v
    if isinstance(v,str): return head(3,len(v.encode()))+v.encode()
    if isinstance(v,list): return head(4,len(v))+b''.join(map(enc,v))
    items=sorted((enc(k),enc(x)) for k,x in v.items()); return head(5,len(items))+b''.join(k+x for k,x in items)
def trie(entries):
    """formats §5: the root of a manifest, a map from names to values (digests, or True in the names view)."""
    if not entries: return digest(T%'trie',enc([b'',None,[]]))
    names=sorted(entries); pre=names[0]
    for n in names[1:]:
        while not n.startswith(pre): pre=pre[:-1]
    kids={}
    for n in names:
        if len(n)>len(pre): kids.setdefault(n[len(pre)],{})[n]=entries[n]
    return digest(T%'trie',enc([pre,entries.get(pre),[[k,trie(c)] for k,c in sorted(kids.items())]]))
# ---- reading what judging adds (formats §8), strictly
class No(Exception): pass
def need(c):
    if not c: raise No()
def I(x):
    """An integer, as formats section 8 reads one: CBOR's true and false are simple values, never 1 and 0, though Python's
    bool is an int."""
    return type(x) is int
def rng(a,b): need(isinstance(a,bytes) and (b is None or isinstance(b,bytes) and a<b))
def rising(xs): need(all(x<y for x,y in zip(xs,xs[1:])))
def apart(n): need(I(n) and 0<=n<8)
def rule(r,depth=1):
    need(isinstance(r,list) and r and depth<=8 and I(r[0])); op,a=r[0],r[1:]
    action=lambda x: need(isinstance(x,bytes) and x not in (b'waive',b'set-aside'))
    def seats(x):
        if x!=0: need(isinstance(x,list) and len(x)==2); rng(*x)
    if op in (0,1): need(len(a)==1 and isinstance(a[0],list) and a[0]); [rule(x,depth+1) for x in a[0]]
    elif op==2: need(not a)
    elif op==3: need(len(a)==4); action(a[0]); seats(a[1]); need(I(a[2]) and a[2]>=1); apart(a[3])
    elif op==4: need(len(a)==5); action(a[0]); seats(a[1]); need(I(a[2]) and I(a[3]) and 1<=a[2]<=a[3]); apart(a[4])
    elif op==5: need(len(a)==2 and isinstance(a[0],bytes)); action(a[1])
    elif op==6: need(len(a)==3); action(a[0]); seats(a[1]); apart(a[2])
    elif op==7: need(len(a)==3); rng(a[0],a[1]); rule(a[2],depth+1)
    elif op==8: need(len(a)==4); seats(a[0]); need(I(a[1]) and a[1]>=1); rule(a[2],depth+1); apart(a[3])   # certified (verdicts.md)
    else: raise No()
def known_digest(x):
    """A digest of the one hash formats section 2 names, SHA-256, number 1: anything else names a hash no kernel knows."""
    return isinstance(x,bytes) and len(x)==33 and x[0]==1
def definition(d):
    """An obligation's definition, with no default written. Returns its id."""
    need(isinstance(d,dict) and set(d)<=set(range(11)) and {0,1,2,3}<=set(d))
    need(isinstance(d[0],bytes)); rng(d[1],d[2]); need(isinstance(d[3],list) and d[3] and all(isinstance(k,bytes) for k in d[3])); rising(d[3])
    if 4 in d: need(isinstance(d[4],list) and len(d[4])==2 and d[4]!=[b'',None]); rng(*d[4])
    if 5 in d: need(I(d[5]) and d[5]>1)
    if 6 in d: apart(d[6]); need(d[6]!=0)
    reads=d.get(7,[])
    if 7 in d: need(isinstance(reads,list) and reads and all(isinstance(x,bytes) for x in reads)); rising(reads)
    if 8 in d:
        need(isinstance(d[8],list) and d[8])
        for f in d[8]: need(isinstance(f,list) and len(f)==4 and (f[0] is None or f[0] in reads) and I(f[3]) and f[3] in (0,1)); rng(f[1],f[2])
    if 9 in d: need(d[9] is True)
    if 10 in d: need(known_digest(d[10]))
    return digest(T%'obligation',enc(d))
# ---- the file
v=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'events.json'))); h=bytes.fromhex
gb=h(v['genesis']['bytes']); g=decode(gb); gid=digest(T%'genesis',gb); assert gid==h(v['genesis']['id'])
enc_bytes=lambda b: (bytes([0x40+len(b)]) if len(b)<24 else bytes([0x58,len(b)]))+b
keys={}
versions=g[2]; assert isinstance(versions,list) and versions and all(I(x) and x>0 for x in versions) and versions==sorted(set(versions)),'kernel versions'
for name,content in g[3].items():
    if not name.startswith(b'seat/'): continue
    sid=digest(T%'seat',b'\x82'+enc_bytes(gid)+enc_bytes(name[5:]))
    assert sid==h(v['seats'][name[5:].decode()]); keys[sid]=decode(content)[0]
for name,content in g[3].items():
    if name.startswith(b'rule/'): rule(decode(content))
    if name.startswith(b'root/'): assert decode(content)=={} and b'seat/'+name[5:] in g[3]
    if name==b'kernel': assert I(decode(content)) and decode(content) in versions,'a kernel entry names a listed version'
entry=lambda name: digest(T%'entry',g[3][name])
known={}; used=set(); defs={}; empty={}; kinds=set()
for row in v['events']:
    n,body,sig=decode(h(row['wire'])); assert I(n) and n==1 and len(sig)==64
    e=decode(body); eid=digest(T%'event',body); assert eid==h(row['id']) and e[1]==row['kind'] and e[0]==gid
    key=keys[e[2]]; m=pae(T%'event',body); used.add(key[0])
    assert ok(key,m,sig),'signature'
    assert not ok(key,pae(T%'genesis',body),sig) and not ok(key,m+b'.',sig),'a signature fit other bytes'
    assert all(s in known for s in e[5]) and e[5]==sorted(set(e[5]))
    assert I(e[3]) and ((e[3]==0) if e[4] is None else (known[e[4]][2]==e[2] and known[e[4]][3]+1==e[3]))
    known[eid]=e
    if e[1]=='share': keys[eid]=e[6][1][0]
    b_=e[6][1] if e[6][0]==0 else None; kinds.add(e[1])
    if e[1]=='proposal':
        assert set(b_)<={0,1,2,3,4} and b_[0]==b'main' and known_digest(b_[1])
        rising([r[0] for r in b_[2]])
        for d in b_.get(4,[]): defs[definition(d)]=d
    if e[1]=='obligation':
        assert set(b_)=={0,1} and (b_[0] is None)==(b_[1].get(9) is True) and b_[1][0]!=b'charter' and b_[0] in known
        defs[definition(b_[1])]=b_[1]
    if e[1]=='evidence':
        assert set(b_)<={0,1,2,3,4,5,6} and b_[0] in defs and I(b_[1]) and b_[1] in (0,1,2) and isinstance(b_[2],bytes) and b_.get(5,True) is True
        at=b_[3]; assert set(at)<={0,1,2,3} and at[0] in known and known[at[0]][1]=='proposal' and 3 not in at and at[1]==gid
        version={r[0]:r[2] for r in known[at[0]][6][1][2]}   # the proposal's change, on genesis's empty manifest
        for of,lo,hi,view,root in b_[4]:
            assert of is None and I(view) and view in (0,1); rng(lo,hi)
            part={n:(v if view==0 else True) for n,v in version.items() if lo<=n and (hi is None or n<hi)}
            assert trie(part)==root,'a slice root'
    if e[1]=='vouch': assert set(b_)=={0} and b_[0] in keys and b_[0] not in known
    if e[1]=='verdict':
        assert set(b_)=={0,1,2,3,4} and known[b_[0]][1]=='proposal' and I(b_[4]) and b_[4] in (0,1) and I(b_[3]) and b_[3]>=0
        commons=known[b_[0]][6][1][0]; assert b_[2] is None or b_[2]==entry(b'rule/'+commons),'a rule digest is of its entry'
        assert known_digest(b_[1]) and (b_[1]==gid or commons!=b'charter' or b_[1] in known)
    if e[1]=='ruling':
        form=b_[1][0]; action=b_[0]; assert I(form)
        assert form==(2 if action==b'waive' else 3 if action==b'set-aside' else min(form,1)),'a ruling pairs its action and target'
        if form==2: assert known[b_[1][1]][1]=='proposal' and b_[1][2] in defs
        if form==3: assert known[b_[1][1]][1]=='evidence' or known[b_[1][1]][1]=='ruling' and known[b_[1][1]][6][1][0] not in (b'waive',b'set-aside')
for c in v['not-cbor']:
    try: decode(h(c))
    except Bad: continue
    sys.exit('accepted '+c)
assert used=={1,2} and {'proposal','obligation','evidence','vouch','ruling','verdict'}<=kinds
# ---- what isn't one: each definition, rule and pairing above refuses a damaged copy
d=next(iter(defs.values()))
for bad in ({**d,5:1},{**d,6:0},{**d,6:True},{**d,5:True},{**d,3:[b'b',b'a']},{**d,4:[b'',None]},{**d,9:False},{**d,11:0},{**d,1:b'z',2:b'a'},{**d,7:[b'src'],8:[[None,b'a',b'z',False]]}):
    try: definition(bad)
    except No: continue
    sys.exit('read a bad definition')
nest=[2]
for _ in range(7): nest=[1,[nest]]
rule(nest)
for bad in ([1,[nest]],[8,0,1,nest,0],[3,b'waive',0,1,0],[3,b'approve',0,True,0],[3,b'approve',0,1,False],[True,[nest]],[4,b'a',0,3,2,0],[6,b'veto',1,0],[0,[]],[2,0],[8,0,0,[2],0],[8,0,1,[2]],[8,0,1,[2],8]):
    try: rule(bad)
    except No: continue
    sys.exit('read a bad rule')
assert trie({})==digest(T%'trie',enc([b'',None,[]]))
print('genesis, %d seats, %d events (%d obligations defined, a verdict, slices on real tries) and %d refusals agree'%(len(v['seats']),len(known),len(defs),len(v['not-cbor'])))
# ---- version 2's model worlds (vectors/v2): each says the rules it was judged under and has its answers, and a
# genesis the model took as one lists versions as formats section 9 says, its kernel entry naming one of them; a proofs
# world has as many outcomes as proofs, and each checker lacking a version implements some listed ones
here=os.path.dirname(os.path.abspath(__file__)); n2=0
for name in ('judging','verdicts','proofs'):
    w2=json.load(open(os.path.join(here,'v2',name+'.json')))['worlds']; a2=json.load(open(os.path.join(here,'v2',name+'-answers.json')))
    assert len(w2)==len(a2),'every world has its answers'
    for w,a in zip(w2,a2):
        assert w['judging']==2,'judged under version 2'
        if not a['fit']: continue
        ks=w.get('kernels',[1]); assert ks and all(I(x) and x>0 for x in ks) and ks==sorted(set(ks)),'kernel versions'
        assert all(e[1][1] in ks for e in w['genesis'] if e[0]=='kernel'),'a kernel entry names a listed version'
        assert w.get('impl') is None or set(w['impl'])<set(ks),'a kernel lacking a version implements some listed ones'
        if name=='proofs':
            assert len(a['outcomes'])==len(w['proofs']),'every proof has its outcome'
            assert all(c['impl'] is None or set(c['impl'])<set(ks) for c in w['checkers']),'a checker lacking a version implements some listed ones'
    n2+=len(w2)
print('and %d worlds of vectors/v2, each judged under version 2'%n2)

# ---- version 3 (vectors/v3): a share's obligations (formats §4). Its events with real signatures, each share's
# list read strictly as definitions, none standing, never empty, on a genesis that lists 3; evidence and a waiver
# naming obligations only the shares define; and share bodies that aren't one, each for its reason
v3=json.load(open(os.path.join(here,'v3','events.json')))
def share_list(b,versions):
    """A share body's 4, as formats §4 reads it: the ids of its definitions. No if it doesn't read."""
    need(isinstance(b,dict) and set(b)<={0,1,2,3,4} and {0,1,2}<=set(b))
    if 4 not in b: return []
    need(isinstance(b[4],list) and b[4] and any(I(x) and x>=3 for x in versions))
    for d in b[4]: need(9 not in d)
    return [definition(d) for d in b[4]]
gens={}
for k in ('genesis','old'):
    gb=h(v3[k]['bytes']); g3=decode(gb); gid=digest(T%'genesis',gb); assert gid==h(v3[k]['id'])
    gens[k]=(gid,g3)
gid,g3=gens['genesis']; assert 3 in g3[2] and I(decode(g3[3][b'kernel'])) and decode(g3[3][b'kernel'])==3,'version 3 listed and in force'
assert max(gens['old'][1][2])<3,'the old ledger lists no version past 2'
keys={}
for name,content in g3[3].items():
    if name.startswith(b'seat/'):
        sid=digest(T%'seat',b'\x82'+enc_bytes(gid)+enc_bytes(name[5:])); assert sid==h(v3['seats'][name[5:].decode()]); keys[sid]=decode(content)[0]
known={}; defs3={}; chain={}; n3=0
for row in v3['events']:
    n,body,sig=decode(h(row['wire'])); e=decode(body); eid=digest(T%'event',body)
    assert I(n) and n==1 and eid==h(row['id']) and e[0]==gid and e[1]==row['kind'] and ok(keys[e[2]],pae(T%'event',body),sig),'signature'
    b_=e[6][1]; known[eid]=e
    if e[1]=='share':
        keys[eid]=b_[0]; mine=share_list(b_,g3[2]); n3+=len(mine)
        for d in b_.get(4,[]): defs3[definition(d)]=d
        chain[eid]=chain.get(e[2],[])+mine                                     # the path's lists: a share below can't shed its parent's
    if e[1]=='proposal': proposal=(eid,chain.get(e[2],[]))
    if e[1]=='evidence': assert b_[0] in defs3 and b_[0] in proposal[1] and b_[3][0]==proposal[0],'evidence toward a share chain obligation'
    if e[1]=='ruling' and b_[0]==b'waive': assert b_[1][2] in defs3 and b_[1][1]==proposal[0],'a waiver of a share chain obligation'
assert len(proposal[1])==2,'the proposal carries both shares\' lists'
for r in v3['refused']:
    n,body,sig=decode(h(r['wire'])); e=decode(body); on=gens[r['genesis'] or 'genesis']
    assert e[1]=='share' and e[0]==on[0]
    try: share_list(e[6][1],on[1][2])
    except No: continue
    sys.exit('read a share that is no event: '+r['why'])
print('vectors/v3: %d events, %d obligations shares list, %d share bodies refused'%(len(v3['events']),n3,len(v3['refused'])))
n3=0
for name in ('judging','verdicts','proofs'):
    w3=json.load(open(os.path.join(here,'v3',name+'.json')))['worlds']; a3=json.load(open(os.path.join(here,'v3',name+'-answers.json')))
    assert len(w3)==len(a3),'every world has its answers'
    for w,a in zip(w3,a3):
        assert w['judging']==3,'judged under version 3'
        if not a['fit']: continue
        ks=w.get('kernels',[1]); assert ks and all(I(x) and x>0 for x in ks) and ks==sorted(set(ks)),'kernel versions'
        assert all(e[1][1] in ks for e in w['genesis'] if e[0]=='kernel'),'a kernel entry names a listed version'
        if name=='proofs': assert len(a['outcomes'])==len(w['proofs']),'every proof has its outcome'
    n3+=len(w3)
print('and %d worlds of vectors/v3, each judged under version 3'%n3)
