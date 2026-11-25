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
T='application/vnd.x.%s.v1+cbor'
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
# ---- the file
v=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'events.json'))); h=bytes.fromhex
gb=h(v['genesis']['bytes']); g=decode(gb); gid=digest(T%'genesis',gb); assert gid==h(v['genesis']['id'])
enc_bytes=lambda b: (bytes([0x40+len(b)]) if len(b)<24 else bytes([0x58,len(b)]))+b
keys={}
for name,content in g[3].items():
    if not name.startswith(b'seat/'): continue
    sid=digest(T%'seat',b'\x82'+enc_bytes(gid)+enc_bytes(name[5:]))
    assert sid==h(v['seats'][name[5:].decode()]); keys[sid]=decode(content)[0]
known={}; used=set()
for row in v['events']:
    n,body,sig=decode(h(row['wire'])); assert n==1 and len(sig)==64
    e=decode(body); eid=digest(T%'event',body); assert eid==h(row['id']) and e[1]==row['kind'] and e[0]==gid
    key=keys[e[2]]; m=pae(T%'event',body); used.add(key[0])
    assert ok(key,m,sig),'signature'
    assert not ok(key,pae(T%'genesis',body),sig) and not ok(key,m+b'.',sig),'a signature fit other bytes'
    assert all(s in known for s in e[5]) and e[5]==sorted(set(e[5]))
    assert (e[3]==0) if e[4] is None else (known[e[4]][2]==e[2] and known[e[4]][3]+1==e[3])
    known[eid]=e
    if e[1]=='share': keys[eid]=e[6][1][0]
for c in v['not-cbor']:
    try: decode(h(c))
    except Bad: continue
    sys.exit('accepted '+c)
assert used=={1,2}
print('genesis, %d seats, %d events and %d refusals agree'%(len(v['seats']),len(known),len(v['not-cbor'])))
