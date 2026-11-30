"""The report's cost in the model, in Python (docs/strength.md section 15): a council of 3 of n with a veto on each seat's
own change, and a `certified` charter over three counts of 2 with the author apart. Each prints the time for every
decision and for growth, growth's fewests and where its limit stopped it, and the carryings growth's closures read.
Usage: cost.py council|certified n[,n...]; GLIMIT=k reads growth with a limit of k carryings"""
import os, sys, time
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import model, sim
if os.environ.get('PYTHONHASHSEED')!='0': sys.exit('set PYTHONHASHSEED=0: worlds depend on hash order')
EVERY=sim.EVERY; ALL=model.ALL; C1=sim.C1; genesis=sim.genesis
def t_report(name,g):
    b=sim.build(sim.recipe(g),model.Model); R=model.Report(b.m,b.R(),glimit=int(os.environ.get('GLIMIT',model.GLIMIT)))
    t=time.time(); cs=[R.cells(X) for X in R.commons()]; t1=time.time()-t
    n=sum(len(c) for c in cs); print('%-52s live %2d, %3d cells: decisions %6.1fs'%(name,len(b.ch().live),n,t1),flush=True)
    t=time.time(); gr=R.growth(); t2=time.time()-t
    print('%-52s live %2d, %3d cells: decisions %6.1fs, growth %6.1fs: grow %s, take %s, stopped %s, %d carryings'%(name,len(b.ch().live),n,t1,t2,gr[0],gr[2],gr[5],R.gsteps),flush=True)
which=sys.argv[1] if len(sys.argv)>1 else 'council'
for n in [int(x) for x in (sys.argv[2] if len(sys.argv)>2 else '6').split(',')]:
    seats={'s%02d'%i:EVERY for i in range(n)}
    if which=='council':
        t_report('%d seats, council of 3 of %d, a veto'%(n,n),genesis(seats,{'charter':('all',('count','approve',ALL,3,()),('changes','seat/','seat0',('none','veto','subjects',()))),'main':('count','approve',ALL,3,())}))
    else:
        third=n//3; rng=[('s%02d'%(k*third),'s%02d'%((k+1)*third) if k<2 else None) for k in range(3)]
        hard=('all',)+tuple(('count','approve',sc,2,('author',)) for sc in rng)
        t_report('%d seats, certified over three counts, author apart'%n,genesis(seats,{'charter':('certified',ALL,1,('author',),hard),'main':C1}))
