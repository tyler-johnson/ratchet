"""What should happen when evidence disagrees? Compares rules under flakes and under-reported inputs.
 none      ignore
 both      a contradicted result carries nowhere (the rule in foundations)
 pass-only a contradicted pass carries nowhere; a fail keeps carrying
 settle    pass-only, plus: on a contradiction each side is re-run on its own version (best of 5) and the
           losing evidence is set aside"""
import random, sys
import landing as L
def runx(c,M,fl,ur,rng):
    r=L.Rec(M); ok=L.CHECKS[c](r)
    if rng.random()<fl: ok=not ok
    sl=r.sl
    if ur and rng.random()<ur: sl=[s for s in sl if s[2]=='full'][:1] or sl[:1]      # forgets what it listed
    return dict(ob=c,ok=ok,at=dict(M),sl=[(lo,hi,v,L.view[v](M,lo,hi)) for lo,hi,v in sl],ent={},aside=False)
H=lambda e,M: L.holds(e,M,'slices')
def contra(e,E): return [o for o in E if not o['aside'] and o['ob']==e['ob'] and o['ok']!=e['ok'] and (H(e,o['at']) or H(o,e['at']))]
def met(c,E,M,mode):
    E=[e for e in E if e['ob']==c and not e['aside']]; cur=[]
    for e in E:
        if e['at']==M: cur.append(e)
        elif H(e,M):
            if mode=='both' and contra(e,E): continue
            if mode in('pass-only','settle') and e['ok'] and contra(e,E): continue
            cur.append(e)
    return bool(cur) and all(e['ok'] for e in cur)
def sim(mode,fl,ur,seed,rounds=90,width=4):
    rng=random.Random(seed); start={'cap':8,'d/1':1,'d/2':1,'d/3':1,'c/base':1}; main=dict(start); E=[]; st=dict(landed=0,bad=0,runs=0,good_refused=0,tries=0,aside=0,wrong_aside=0)
    def need(c,M):
        if met(c,E,M,mode): return
        e=runx(c,M,fl,ur,rng); st['runs']+=1; E.append(e)
        if mode=='settle':
            for side in [e]+contra(e,E):
                if not contra(side,E): continue
                votes=[side['ok']]
                for _ in range(4): votes.append(runx(c,side['at'],fl,ur,rng)['ok']); st['runs']+=1
                if votes.count(side['ok'])<3:
                    side['aside']=True; st['aside']+=1
                    st['wrong_aside']+= (L.CHECKS[c](L.Rec(side['at']))==side['ok'])
                    if side is e: n=runx(c,M,0,ur,rng); n['ok']=not side['ok']; E.append(n)
    truth=lambda M: all(L.CHECKS[c](L.Rec(M)) for c in L.CHECKS)
    for _ in range(rounds):
        base=dict(main); props=[]
        for _ in range(width):
            ch=L.edit(base,rng); v=L.apply(base,ch)
            for c in L.CHECKS: need(c,v)
            if all(met(c,E,v,mode) for c in L.CHECKS): props.append(ch)
            elif truth(v): st['good_refused']+=1
            st['tries']+=1
        for ch in props:
            if any(main.get(n)!=base.get(n) for n in ch): continue
            V=L.apply(main,ch)
            for c in L.CHECKS: need(c,V)
            if not all(met(c,E,V,mode) for c in L.CHECKS): st['good_refused']+=truth(V); continue
            st['landed']+=1
            if truth(V): main=V
            else: st['bad']+=1; main=dict(start); base=dict(start)
        E=E[-60:]
    return st
for fl,ur in ((0,0),(.05,0),(.2,0),(0,.3),(.05,.3)):
    for mode in ('none','both','pass-only','settle'):
        t={}
        for s in range(5):
            for k,v in sim(mode,fl,ur,s).items(): t[k]=t.get(k,0)+v
        print(f"flake {fl:>4.0%} under-report {ur:>4.0%} {mode:10} landed {t['landed']:4} broken {t['bad']:3} ({t['bad']/max(1,t['landed']):5.1%}) good refused {t['good_refused']:4} of {t['tries']} tries  runs {t['runs']:5} set aside {t['aside']} wrongly {t['wrong_aside']}",flush=True)
